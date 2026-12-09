//! The Copernicus DEM GLO-90 tiles for the offline file. `glisr data update` downloads the 1°
//! cells that touch the coverage into `<offline dir>/dem/`, and `tracks::elevation` reads them
//! before it asks the Elevation API of Open-Meteo.

mod decode;
#[cfg(test)]
pub(crate) mod fixture;
mod grid;
mod tiles;

use std::path::Path;

use anyhow::Context;
use geo::{BoundingRect, Intersects, MultiPolygon, Rect, coord};
use reqwest::StatusCode;

use super::{shape, update::Environment, update::megabytes};

pub(crate) use tiles::Tiles;

/// The tiles of the Copernicus DEM on AWS.
pub(crate) const BASE_URL: &str = "https://copernicus-dem-90m.s3.amazonaws.com";

/// The notice of article 6 (b) of the licence of the WorldDEM-90, for modified data: glisr
/// interpolates the values between the pixels.
pub(crate) const CREDIT: &str = "produced using Copernicus WorldDEM™-90 © DLR e.V. 2010-2014 and \
     © Airbus Defence and Space GmbH 2014-2018 provided under COPERNICUS by the European Union and \
     ESA; all rights reserved";

/// The directory of the tiles inside the offline directory.
pub(super) const DIRECTORY: &str = "dem";

/// The inset of a cell in degrees: about 0.1 mm.
const EDGE: f64 = 1e-9;

/// The south-west corner of a 1° cell in whole degrees: latitude and longitude.
type Cell = (i32, i32);

/// The cell that holds `latitude` and `longitude`.
fn cell_of(latitude: f64, longitude: f64) -> Cell {
    let whole =
        |degrees: f64| i32::try_from(tuilibr::cells::trunc_to_i64(degrees.floor())).unwrap_or(0);
    (whole(latitude), whole(longitude))
}

/// The label of a cell as the bucket spells it, `N50_00_E010_00`.
fn label((latitude, longitude): Cell) -> String {
    let north = if latitude < 0 { 'S' } else { 'N' };
    let east = if longitude < 0 { 'W' } else { 'E' };
    format!(
        "{north}{:02}_00_{east}{:03}_00",
        latitude.abs(),
        longitude.abs()
    )
}

/// The name of the tile file of a cell, `N50E010.tif`.
fn file_name(cell: Cell) -> String {
    format!("{}.tif", label(cell).replace("_00", "").replace('_', ""))
}

/// The URL of the tile of a cell on the server `base`.
fn url(base: &str, cell: Cell) -> String {
    let name = format!("Copernicus_DSM_COG_30_{}_DEM", label(cell));
    format!("{base}/{name}/{name}.tif")
}

/// The cells that touch one of `shapes`, in the order south to north, then west to east.
fn cells(shapes: &[MultiPolygon<f64>]) -> Vec<Cell> {
    let mut cells = std::collections::BTreeSet::new();
    for polygon in shapes.iter().flat_map(|shape| &shape.0) {
        let Some(bounds) = polygon.bounding_rect() else {
            continue;
        };
        let (south, west) = cell_of(bounds.min().y, bounds.min().x);
        let (north, east) = cell_of(bounds.max().y, bounds.max().x);
        for latitude in south..=north {
            for longitude in west..=east {
                if polygon.intersects(&square((latitude, longitude))) {
                    cells.insert((latitude, longitude));
                }
            }
        }
    }
    cells.into_iter().collect()
}

/// The area of a cell, `EDGE` smaller on each side, so a shape that only touches its edge misses
/// it.
fn square((latitude, longitude): Cell) -> Rect<f64> {
    let (south, west) = (f64::from(latitude) + EDGE, f64::from(longitude) + EDGE);
    Rect::new(
        coord! { x: west, y: south },
        coord! { x: west + 1.0 - 2.0 * EDGE, y: south + 1.0 - 2.0 * EDGE },
    )
}

/// The step `dem`: downloads the missing tiles of the coverage, keeps a present tile and removes
/// each `.tif` of a cell outside the coverage. A cell without land has no tile, and its answer 403
/// or 404 is no error. A failed download counts as failed and the step goes on, so the import
/// asks the API for the points of that tile.
pub(super) fn download(context: &Environment<'_>) -> anyhow::Result<String> {
    let directory = context.directory.join(DIRECTORY);
    std::fs::create_dir_all(&directory)
        .with_context(|| format!("create {}", directory.display()))?;
    // A crash during a tile write leaves its temp file. A file of the last hour can belong to a
    // second update that still runs.
    let hour = std::time::Duration::from_hours(1);
    if let Err(error) = tuilibr::files::remove_stale_temps(&directory, hour) {
        tracing::debug!(%error, "the old temp files of the tiles stay");
    }
    let cells = cells(&coverage(context.connection)?);
    let (mut present, mut new, mut failed, mut bytes) = (0_usize, 0_usize, 0_usize, 0_u64);
    for &cell in &cells {
        let path = directory.join(file_name(cell));
        let fetched = if is_tiff_file(&path) {
            None
        } else {
            let url = url(context.tools.dem, cell);
            match context.runtime.block_on(fetch(context.client, &url, &path)) {
                Ok(None) if path.exists() => {
                    // A cell without land keeps no file, so a bad file of an older run goes.
                    std::fs::remove_file(&path)
                        .with_context(|| format!("remove {}", path.display()))?;
                    continue;
                }
                Ok(length) => length,
                Err(error) => {
                    tracing::warn!("{error:#}");
                    failed += 1;
                    continue;
                }
            }
        };
        new += usize::from(fetched.is_some());
        if let Some(length) = fetched.or_else(|| std::fs::metadata(&path).ok().map(|m| m.len())) {
            present += 1;
            bytes += length;
        }
    }
    let removed = remove_outside(&directory, &cells)?;
    Ok(format!(
        "{present} tiles, {new} new, {failed} failed, {removed} removed, {}",
        megabytes(bytes)
    ))
}

/// Removes each `.tif` of `directory` that is no tile of `cells`, and each `.tif.part`, by its
/// exact path. It gives their count.
fn remove_outside(directory: &Path, cells: &[Cell]) -> anyhow::Result<usize> {
    let kept: Vec<String> = cells.iter().map(|&cell| file_name(cell)).collect();
    let mut removed = 0;
    for entry in std::fs::read_dir(directory)? {
        let name = entry?.file_name().to_string_lossy().into_owned();
        // A crash of an older release left a `<tile>.tif.part`. No release writes it now.
        let tile = Path::new(&name).extension() == Some("tif".as_ref());
        if tile && !kept.contains(&name) || name.ends_with(".tif.part") {
            let path = directory.join(&name);
            std::fs::remove_file(&path).with_context(|| format!("remove {}", path.display()))?;
            removed += 1;
        }
    }
    Ok(removed)
}

/// The coverage shapes of the new file.
fn coverage(connection: &rusqlite::Connection) -> anyhow::Result<Vec<MultiPolygon<f64>>> {
    connection
        .prepare("SELECT shape FROM coverage ORDER BY rowid")?
        .query_map([], |row| row.get::<_, String>(0))?
        .map(|text| Ok(shape::multi_polygon(&shape::read(&text?)?)))
        .collect()
}

/// `true` when `bytes` start with the magic of a little-endian or a big-endian TIFF file.
fn is_tiff(bytes: &[u8]) -> bool {
    bytes.starts_with(b"II*\0") || bytes.starts_with(b"MM\0*")
}

/// `true` when `path` holds a TIFF file, so a bad tile of an older run downloads again.
fn is_tiff_file(path: &Path) -> bool {
    let mut magic = [0_u8; 4];
    std::fs::File::open(path)
        .and_then(|mut file| std::io::Read::read_exact(&mut file, &mut magic))
        .is_ok_and(|()| is_tiff(&magic))
}

/// Downloads one tile through a temp file. It gives the size, or `None` for a cell without a
/// tile.
async fn fetch(client: &reqwest::Client, url: &str, path: &Path) -> anyhow::Result<Option<u64>> {
    let response = client
        .get(url)
        .send()
        .await
        .with_context(|| format!("download {url}"))?;
    if matches!(
        response.status(),
        StatusCode::NOT_FOUND | StatusCode::FORBIDDEN
    ) {
        return Ok(None);
    }
    let body = response
        .error_for_status()
        .with_context(|| format!("download {url}"))?
        .bytes()
        .await
        .with_context(|| format!("download {url}"))?;
    // A captive portal answers 200 with an HTML page, which must not become a tile.
    anyhow::ensure!(is_tiff(&body), "download {url}: the answer is no TIFF file");
    // The tile reaches the disk before the rename, because the next update keeps every file
    // with the TIFF magic, also one that a crash cut short.
    tuilibr::files::write_atomic(path, &body, None)
        .with_context(|| format!("write {}", path.display()))?;
    Ok(Some(body.len() as u64))
}

#[cfg(test)]
mod tests;
