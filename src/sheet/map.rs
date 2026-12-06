//! The overview map of the sheet: the grey tiles of basemap.de, the track in a wide black line
//! with the marks of its start and its end, and the POIs as dots in colours that print. The
//! tiles come through the tile cache, as for the map of the Routes tab.

use std::io::Cursor;

use image::{DynamicImage, ImageFormat};
use jiff::Timestamp;

use crate::{
    chart::fit::Fit,
    map::{
        Pin,
        fetch::{Blocked, TileFetch},
        layer::Sources,
        render::{self, Look, Scene, TrackLine},
        tiles::{MAX_ZOOM, MapFrame},
    },
    model::{Coordinate, MapLayer},
};

/// The pixels of the map: 190 × 140 mm at about 214 dpi.
pub(super) const SIZE: (u32, u32) = (1600, 1180);

/// The layer of the sheet: grey, so the black track and the dots stand out on paper.
pub(super) const LAYER: MapLayer = MapLayer::BasemapDe;

/// The colours of the POI groups on paper, in the order of `PoiGroup::ALL`: a dark blue, an
/// orange, a dark green and a grey. The ANSI colours of a dark theme are too pale for paper.
const PRINT_COLORS: [[u8; 3]; 4] = [
    [0x0a, 0x6b, 0xb3],
    [0xd9, 0x6c, 0x00],
    [0x2e, 0x8b, 0x57],
    [0x55, 0x55, 0x55],
];

/// The share of each side that the map adds around the track.
const MARGIN: f64 = 0.06;

/// Where the tiles come from and how the render softens them.
pub(crate) struct Tiles {
    pub(crate) client: reqwest::Client,
    pub(crate) sources: Sources,
    pub(crate) dir: std::path::PathBuf,
    pub(crate) look: Look,
}

/// The PNG of the map of `lines` with `pins`. The error names why no tile came.
pub(super) async fn picture(
    tiles: &Tiles,
    lines: &[Vec<Coordinate>],
    pins: Vec<Pin>,
) -> Result<Vec<u8>, String> {
    let frame = frame(lines).ok_or("the track has no point")?;
    let fetch = TileFetch::new(
        tiles.client.clone(),
        tiles.sources.clone(),
        tiles.dir.clone(),
        Blocked::default(),
    );
    let fetched = fetch.all(LAYER, &frame.tiles(), Timestamp::now()).await;
    if fetched.arrived.is_empty() {
        return Err(fetched
            .errors
            .into_iter()
            .next()
            .unwrap_or_else(|| "the map has no tile".to_owned()));
    }
    let scene = Scene {
        tracks: vec![TrackLine {
            lines: lines.to_vec(),
            color: [0, 0, 0],
            alpha: 0xff,
            bright: true,
            marked: true,
        }],
        pins,
        poi_colors: PRINT_COLORS,
        pin_ring: [0xff, 0xff, 0xff],
        wide: true,
        ..Scene::default()
    };
    let look = tiles.look;
    let picture =
        tokio::task::spawn_blocking(move || render::render(&frame, &fetched.arrived, &scene, look))
            .await
            .map_err(|error| format!("draw the map: {error}"))?;
    let mut png = Cursor::new(Vec::new());
    DynamicImage::ImageRgb8(picture)
        .write_to(&mut png, ImageFormat::Png)
        .map_err(|error| format!("encode the map: {error}"))?;
    Ok(png.into_inner())
}

/// The frame of the map around `lines`, one zoom level above the fit, so the tiles shrink and
/// stay sharp on paper. `None` without a point.
pub(super) fn frame(lines: &[Vec<Coordinate>]) -> Option<MapFrame> {
    let (south_west, north_east) = bounds(lines)?;
    let (width, height) = SIZE;
    let cells = (u16::try_from(width).ok()?, u16::try_from(height).ok()?);
    let fit = Fit::new(south_west, north_east, cells, (1, 1))?;
    let anchor = Coordinate {
        latitude: f64::midpoint(south_west.latitude, north_east.latitude),
        longitude: f64::midpoint(south_west.longitude, north_east.longitude),
    };
    let fitted = MapFrame::fit(&fit, anchor, SIZE)?;
    if fitted.scale <= 1.0 || fitted.zoom >= MAX_ZOOM {
        return Some(fitted);
    }
    Some(MapFrame::around(
        fitted.centre_share(),
        fitted.zoom + 1,
        fitted.scale / 2.0,
        SIZE,
    ))
}

/// The box of `lines` with `MARGIN` on each side.
fn bounds(lines: &[Vec<Coordinate>]) -> Option<(Coordinate, Coordinate)> {
    let mut points = lines.iter().flatten();
    let first = *points.next()?;
    let (mut south_west, mut north_east) = (first, first);
    for point in points {
        south_west.latitude = south_west.latitude.min(point.latitude);
        south_west.longitude = south_west.longitude.min(point.longitude);
        north_east.latitude = north_east.latitude.max(point.latitude);
        north_east.longitude = north_east.longitude.max(point.longitude);
    }
    let pad_latitude = (north_east.latitude - south_west.latitude) * MARGIN;
    let pad_longitude = (north_east.longitude - south_west.longitude) * MARGIN;
    Some((
        Coordinate {
            latitude: south_west.latitude - pad_latitude,
            longitude: south_west.longitude - pad_longitude,
        },
        Coordinate {
            latitude: north_east.latitude + pad_latitude,
            longitude: north_east.longitude + pad_longitude,
        },
    ))
}
