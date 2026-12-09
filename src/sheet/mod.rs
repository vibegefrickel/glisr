//! The A4 sheet of an adventure for the trip: `glisr route sheet` and `:sheet` of the Routes tab.
//! `prepare` reads the store where the caller runs. `write` splits the track into sections
//! (`sections`), fetches the map of each section, lays out the pages (`layout`) and writes them as
//! one PDF into the cache directory of the sheets (`pdf`, `docs/SHEET-PLAN.md`).

pub(crate) mod content;
pub(crate) mod layout;
pub(crate) mod map;
pub(crate) mod packing;
pub(crate) mod pdf;
pub(crate) mod sections;
pub(crate) mod transport;
pub(crate) mod weather;

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use jiff::tz::TimeZone;

use self::content::Content;
use crate::{
    map::layer,
    model::{Adventure, AdventureId, Coordinate, Forecast, Library, List, Place, TrackKind, Trip},
    store::Store,
    tracks::{file, shape::Shape},
};

/// What the sheet needs from the store: the adventure, the shape of its track, and the way
/// there and the way back of its transport.
#[derive(Debug, Clone)]
pub(crate) struct Prepared {
    pub(crate) adventure: Adventure,
    pub(crate) shape: Shape,
    pub(crate) there: Option<Trip>,
    pub(crate) back: Option<Trip>,
}

/// Reads the adventure `id` for its sheet: the planned track, else the tracked track.
pub(crate) fn prepare(store: &Store, id: AdventureId) -> Result<Prepared> {
    let adventure = store
        .adventures()?
        .into_iter()
        .find(|adventure| adventure.id == id)
        .context("the adventure is gone")?;
    let kind = [TrackKind::Planned, TrackKind::Tracked]
        .into_iter()
        .find(|&kind| adventure.track(kind).is_some())
        .with_context(|| format!("\"{}\" has no track for a sheet", adventure.name))?;
    let bytes = store
        .track_file(id, kind)?
        .context("the GPX file of the track is missing")?;
    let shape = Shape::of(&file::segments(&file::read(&bytes)?));
    let transport = store
        .transports()?
        .into_iter()
        .find(|transport| transport.adventure == Some(id));
    Ok(Prepared {
        adventure,
        shape,
        there: transport.as_ref().map(|transport| transport.there.clone()),
        back: transport.and_then(|transport| transport.back),
    })
}

/// Writes the PDF of the sheet of `prepared` into `dir` and gives its path. A map without tiles
/// leaves its page with an empty frame. The times show in `zone`, the time zone of the Mac.
pub(crate) async fn write(
    prepared: &Prepared,
    tiles: &map::Tiles,
    dir: &Path,
    zone: &TimeZone,
) -> Result<PathBuf> {
    std::fs::create_dir_all(dir).with_context(|| format!("create {}", dir.display()))?;
    let fonts = pdf::fonts()?;
    let adventure = &prepared.adventure;
    let trips = (prepared.there.as_ref(), prepared.back.as_ref());
    let content = Content::of(adventure, trips);
    let first_map = content.first_map_mm();
    let height = |index: usize| {
        if index == 0 {
            first_map
        } else {
            Content::map_mm()
        }
    };
    let sections = sections::plan(&prepared.shape, height);
    let (mut maps, mut pictures) = (Vec::new(), Vec::new());
    let count = sections.len();
    for (index, &section) in sections.iter().enumerate() {
        let part = part(&prepared.shape, section, index + 1 == count);
        let lines = (prepared.shape.lines.as_slice(), part.as_slice());
        match map::picture(tiles, lines, content.pins(), height(index)).await {
            Ok(picture) => {
                maps.push(Some(layout::Map {
                    frame: picture.frame,
                    credit: layer::attribution(picture.layer, usize::MAX),
                }));
                pictures.push(Some(picture.png));
            }
            Err(error) => {
                tracing::warn!(error, adventure = adventure.id.0, "the map of the sheet");
                maps.push(None);
                pictures.push(None);
            }
        }
    }
    let pages = layout::pages(&layout::Sheet {
        content: &content,
        series: &prepared.shape.series,
        sections: &sections,
        maps: &maps,
        zone,
        advance: fonts.advance,
    });
    let bytes = pdf::pdf(&pages, &fonts, &pictures)?;
    let path = dir.join(format!("{}.pdf", stem(adventure)));
    tuilibr::files::write_atomic(&path, &bytes, None)?;
    Ok(path)
}

/// The lines of `shape` on `section`, each run of points on the section as one line.
fn part(shape: &Shape, section: sections::Section, last: bool) -> Vec<Vec<Coordinate>> {
    let mut metres = shape.metres.iter();
    let mut parts = Vec::new();
    for line in &shape.lines {
        let mut run = Vec::new();
        for (&point, &at) in line.iter().zip(metres.by_ref()) {
            if section.holds(at, last) {
                run.push(point);
            } else if !run.is_empty() {
                parts.push(std::mem::take(&mut run));
            }
        }
        if !run.is_empty() {
            parts.push(run);
        }
    }
    parts
}

/// Opens `path` with the macOS command `open`, so the default viewer shows the sheet for the
/// print. The command gets no standard streams, because the TUI owns the terminal.
pub(crate) fn open(path: &Path) -> std::io::Result<()> {
    tuilibr::programs::open("open", path)
}

/// Writes the PDF of the checklist of the packing list `list` into `dir` and gives its path.
pub(crate) fn write_packing(list: &List, library: &Library, dir: &Path) -> Result<PathBuf> {
    std::fs::create_dir_all(dir).with_context(|| format!("create {}", dir.display()))?;
    let fonts = pdf::fonts()?;
    let pages = packing::pages(list, library, fonts.advance);
    let bytes = pdf::pdf(&pages, &fonts, &[])?;
    let path = dir.join(format!("list-{}-{}.pdf", list.id.0, slug(&list.name)));
    tuilibr::files::write_atomic(&path, &bytes, None)?;
    Ok(path)
}

/// Writes the PDF of the forecast of `place` from the day of `now` on into `dir` and gives its
/// path.
pub(crate) fn write_weather(
    place: &Place,
    forecast: Option<&Forecast>,
    now: jiff::Timestamp,
    dir: &Path,
) -> Result<PathBuf> {
    let fonts = pdf::fonts()?;
    let page = weather::page(place, forecast, now, fonts.advance)?;
    let icons = weather::icons(&page);
    let bytes = pdf::pdf(&[page], &fonts, &icons)?;
    let path = dir.join(format!("weather-{}.pdf", slug(&place.title())));
    write_file(&path, &bytes)
}

/// Writes the PDF of the right pane of the Transport tab into `dir` and gives its path.
pub(crate) fn write_transport(
    shown: Option<transport::Shown<'_>>,
    zone: &TimeZone,
    dir: &Path,
) -> Result<PathBuf> {
    let fonts = pdf::fonts()?;
    // A saved transport keeps its id in the name, so it never takes the file of a search.
    let stem = match &shown {
        Some(transport::Shown::Transport { transport, .. }) => {
            format!("transport-{}", transport.id.0)
        }
        _ => "trips".to_owned(),
    };
    let name = shown
        .as_ref()
        .map_or_else(String::new, transport::Shown::title);
    let pages = transport::pages(shown, zone, fonts.advance)?;
    let bytes = pdf::pdf(&pages, &fonts, &[])?;
    let path = dir.join(format!("{stem}-{}.pdf", slug(&name)));
    write_file(&path, &bytes)
}

/// Writes `bytes` to `path` in its directory, which the write makes when it is missing.
fn write_file(path: &Path, bytes: &[u8]) -> Result<PathBuf> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).with_context(|| format!("create {}", dir.display()))?;
    }
    tuilibr::files::write_atomic(path, bytes, None)?;
    Ok(path.to_owned())
}

/// The file name of the sheet without its extension: the id and the name, so two adventures
/// never share a file.
fn stem(adventure: &Adventure) -> String {
    format!("{}-{}", adventure.id.0, slug(&adventure.name))
}

/// `name` in small letters, digits and dashes, for a file name. The slug keeps at most
/// `SLUG_LENGTH` characters, because macOS refuses a file name of more than 255 bytes.
fn slug(name: &str) -> String {
    let mut slug = String::new();
    for character in name.to_lowercase().chars() {
        if character.is_ascii_alphanumeric() {
            slug.push(character);
        } else if !slug.ends_with('-') {
            slug.push('-');
        }
    }
    // The slug is ASCII, so each character is one byte.
    slug.truncate(SLUG_LENGTH);
    slug.trim_matches('-').to_owned()
}

/// The most characters of a slug.
const SLUG_LENGTH: usize = 60;

#[cfg(test)]
mod tests;
