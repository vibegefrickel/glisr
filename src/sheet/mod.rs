//! The A4 sheet of an adventure for the trip: `glisr route sheet` and `:sheet` of the Routes tab.
//! `prepare` reads the store where the caller runs. `write` fetches the map and writes the HTML
//! and the PNG into the cache directory of the sheets. The browser prints the sheet on both
//! sides of one A4 page.

pub(crate) mod html;
pub(crate) mod map;
pub(crate) mod packing;

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use jiff::tz::TimeZone;

use crate::{
    map::{Pin, layer},
    model::{Adventure, AdventureId, Library, List, TrackKind, Trip},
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

/// Writes the sheet of `prepared` and its map into `dir` and gives the path of the HTML. A map
/// without tiles leaves the sheet without a map. The times show in `zone`, the sun times in
/// `sun_zone`, the zone of the place.
pub(crate) async fn write(
    prepared: &Prepared,
    tiles: &map::Tiles,
    dir: &Path,
    (zone, sun_zone): (&TimeZone, &TimeZone),
) -> Result<PathBuf> {
    std::fs::create_dir_all(dir).with_context(|| format!("create {}", dir.display()))?;
    let adventure = &prepared.adventure;
    let stem = stem(adventure);
    let map_file = format!("{stem}.png");
    let map = match map::picture(tiles, &prepared.shape.lines, pins(adventure)).await {
        Ok(png) => {
            tuilibr::files::write_atomic(&dir.join(&map_file), &png, None)?;
            true
        }
        Err(error) => {
            tracing::warn!(error, adventure = adventure.id.0, "the map of the sheet");
            false
        }
    };
    let year = jiff::Timestamp::now()
        .to_zoned_datetime(zone.clone())
        .year();
    let credit = layer::attribution(map::LAYER, usize::MAX, year);
    let sheet = html::Sheet {
        adventure,
        series: &prepared.shape.series,
        trips: (prepared.there.as_ref(), prepared.back.as_ref()),
        map: map.then_some((map_file.as_str(), credit.as_str())),
        zone,
        sun_zone,
    };
    let path = dir.join(format!("{stem}.html"));
    tuilibr::files::write_atomic(&path, html::html(&sheet).as_bytes(), None)?;
    Ok(path)
}

/// Opens `path` with the macOS command `open`, so the default browser shows the sheet for the
/// print. The command gets no standard streams, because the TUI owns the terminal.
pub(crate) fn open(path: &Path) -> std::io::Result<()> {
    tuilibr::programs::open("open", path)
}

/// The POIs as the dots of the map. The fetch stores them on the track on top.
fn pins(adventure: &Adventure) -> Vec<Pin> {
    adventure
        .top_track()
        .and_then(|kind| adventure.track(kind))
        .map_or_else(Vec::new, |track| {
            track
                .pois
                .iter()
                .map(|poi| Pin {
                    at: poi.at,
                    focused: false,
                    group: poi.category.group(),
                })
                .collect()
        })
}

/// Writes the sheet of the packing list `list` into `dir` and gives its path.
pub(crate) fn write_packing(list: &List, library: &Library, dir: &Path) -> Result<PathBuf> {
    std::fs::create_dir_all(dir).with_context(|| format!("create {}", dir.display()))?;
    let path = dir.join(format!("list-{}-{}.html", list.id.0, slug(&list.name)));
    tuilibr::files::write_atomic(&path, packing::html(list, library).as_bytes(), None)?;
    Ok(path)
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
