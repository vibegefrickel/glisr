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
        let layer = (adventure.map_layer, height(index));
        match map::picture(tiles, lines, content.pins(), layer).await {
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
    let (dir, prefix, stem) = (dir.to_owned(), prefix(adventure), stem(adventure));
    // The PDF and the file write block, so they run on a thread of the blocking pool.
    tokio::task::spawn_blocking(move || {
        let bytes = pdf::pdf(&pages, &fonts, &pictures)?;
        write_sheet(&dir, &prefix, &stem, &bytes)
    })
    .await?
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
    let fonts = pdf::fonts()?;
    let pages = packing::pages(list, library, fonts.advance);
    let bytes = pdf::pdf(&pages, &fonts, &[])?;
    let prefix = format!("list-{}-", list.id.0);
    write_sheet(
        dir,
        &prefix,
        &format!("{prefix}{}", slug(&list.name)),
        &bytes,
    )
}

/// Writes the PDF of the forecast of `place` from the day of `now` on into `dir` and gives its
/// path. The name holds the id, so two places of the same name never share a file.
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
    let prefix = format!("weather-{}-", place.id());
    let stem = format!("{prefix}{}", slug(&place.title()));
    write_sheet(dir, &prefix, &stem, &bytes)
}

/// Writes the PDF of the right pane of the Transport tab into `dir` and gives its path.
pub(crate) fn write_transport(
    shown: Option<transport::Shown<'_>>,
    zone: &TimeZone,
    dir: &Path,
) -> Result<PathBuf> {
    let fonts = pdf::fonts()?;
    // A saved transport keeps its id in the name, so it never takes the file of a search.
    let prefix = match &shown {
        Some(transport::Shown::Transport { transport, .. }) => {
            format!("transport-{}-", transport.id.0)
        }
        _ => "trips-".to_owned(),
    };
    let name = shown
        .as_ref()
        .map_or_else(String::new, transport::Shown::title);
    let pages = transport::pages(shown, zone, fonts.advance)?;
    let bytes = pdf::pdf(&pages, &fonts, &[])?;
    write_sheet(dir, &prefix, &format!("{prefix}{}", slug(&name)), &bytes)
}

/// Writes `bytes` to `<dir>/<stem>.pdf`, and makes `dir` when it is missing. `prefix` names the
/// kind and the id of the sheet. The write first removes the older sheets of the same prefix,
/// so a rename leaves no old file in the cache.
fn write_sheet(dir: &Path, prefix: &str, stem: &str, bytes: &[u8]) -> Result<PathBuf> {
    std::fs::create_dir_all(dir).with_context(|| format!("create {}", dir.display()))?;
    let file = format!("{stem}.pdf");
    let path = dir.join(&file);
    tuilibr::files::write_atomic(&path, bytes, None)?;
    // The old sheets go only after the new one is on the disk, so a failed write keeps them.
    remove_older(dir, prefix, &file);
    Ok(path)
}

/// Removes each PDF in `dir` whose name starts with `prefix`, but `keep`, each by its exact
/// path. Each prefix ends with a dash after the id, so the prefix of id 1 never matches id 12. A
/// failed removal only goes to the log.
fn remove_older(dir: &Path, prefix: &str, keep: &str) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        let pdf = Path::new(name)
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("pdf"));
        if name != keep && name.starts_with(prefix) && pdf {
            let path = entry.path();
            if let Err(error) = std::fs::remove_file(&path) {
                tracing::warn!(%error, path = %path.display(), "remove an older sheet");
            }
        }
    }
}

/// The start of the file name of each sheet of the adventure: its id and a dash.
fn prefix(adventure: &Adventure) -> String {
    format!("{}-", adventure.id.0)
}

/// The file name of the sheet without its extension: the id and the name, so two adventures
/// never share a file.
fn stem(adventure: &Adventure) -> String {
    format!("{}{}", prefix(adventure), slug(&adventure.name))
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
