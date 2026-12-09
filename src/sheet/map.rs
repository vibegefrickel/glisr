//! The map of one section of the sheet: the tiles of the layer of the adventure, the protected
//! areas of the offline copy, the whole track thin and grey, the section in a wide black line,
//! and the POIs as dots in colours that print. The tiles come through the tile cache, as for the
//! map of the Routes tab.

use std::io::Cursor;

use geo::Rect;
use image::{DynamicImage, ImageFormat};
use jiff::Timestamp;

use super::sections;
use crate::{
    areas,
    chart::fit::Fit,
    map::{
        Pin,
        fetch::{Blocked, TileFetch},
        layer::Sources,
        render::{self, Look, Scene, TrackLine},
        tiles::MapFrame,
    },
    model::{Coordinate, MapLayer},
    offline,
};

/// The pixels across a map: `sections::MAP_WIDTH_MM` at about 214 dpi.
pub(super) const WIDTH_PX: u32 = 1600;

/// The pixels of a map of `height_mm`.
pub(super) fn size(height_mm: f64) -> (u32, u32) {
    let height = f64::from(WIDTH_PX) * height_mm / sections::MAP_WIDTH_MM;
    (WIDTH_PX, tuilibr::cells::round_to_u32(height).max(1))
}

/// The colour of the protected areas on paper.
const AREA_PRINT: [u8; 3] = [0xc0, 0x30, 0x60];

/// The grey of the rest of the track outside the section.
const REST_PRINT: [u8; 3] = [0x80, 0x80, 0x80];

/// The colours of the POI groups on paper, in the order of `PoiGroup::ALL`: a dark blue, an
/// orange, a dark green and a grey. The ANSI colours of a dark theme are too pale for paper.
const PRINT_COLORS: [[u8; 3]; 4] = [
    [0x0a, 0x6b, 0xb3],
    [0xd9, 0x6c, 0x00],
    [0x2e, 0x8b, 0x57],
    [0x55, 0x55, 0x55],
];

/// Where the tiles come from and how the render softens them.
pub(crate) struct Tiles {
    pub(crate) client: reqwest::Client,
    pub(crate) sources: Sources,
    pub(crate) dir: std::path::PathBuf,
    pub(crate) look: Look,
    /// The servers that blocked glisr. The TUI passes the value of its map, so a blocked server
    /// also gets no request from the sheet.
    pub(crate) blocked: Blocked,
    /// The offline copy with the protected areas. `None` draws no areas.
    pub(crate) offline: Option<offline::Source>,
}

/// The map of one section: the PNG, its frame for the labels, and its layer for the credit.
pub(super) struct Picture {
    pub(super) png: Vec<u8>,
    pub(super) frame: MapFrame,
    pub(super) layer: MapLayer,
}

/// The map of the section `part` of the track `all` on `layer`, the layer of the adventure,
/// with `pins`. The error names why no tile came.
pub(super) async fn picture(
    tiles: &Tiles,
    (all, part): (&[Vec<Coordinate>], &[Vec<Coordinate>]),
    pins: Vec<Pin>,
    (layer, height_mm): (MapLayer, f64),
) -> Result<Picture, String> {
    let points: Vec<Coordinate> = part.iter().flatten().copied().collect();
    let frame = frame(&points, height_mm, layer.max_zoom()).ok_or("the section has no point")?;
    let fetch = TileFetch::new(
        tiles.client.clone(),
        tiles.sources.clone(),
        tiles.dir.clone(),
        tiles.blocked.clone(),
    );
    let fetched = fetch.all(layer, &frame.tiles(), Timestamp::now()).await;
    if fetched.arrived.is_empty() {
        return Err(fetched
            .errors
            .into_iter()
            .next()
            .unwrap_or_else(|| "the map has no tile".to_owned()));
    }
    let offline = tiles.offline.clone();
    let shapes = tokio::task::spawn_blocking(move || area_shapes(offline.as_ref(), &frame))
        .await
        .unwrap_or_default();
    let scene = Scene {
        areas: shapes,
        area_color: AREA_PRINT,
        tracks: vec![
            TrackLine {
                lines: all.to_vec(),
                color: REST_PRINT,
                alpha: 0xff,
                bright: false,
                marked: true,
            },
            TrackLine {
                lines: part.to_vec(),
                color: [0, 0, 0],
                alpha: 0xff,
                bright: true,
                marked: false,
            },
        ],
        pins,
        poi_colors: PRINT_COLORS,
        pin_ring: [0xff, 0xff, 0xff],
        wide: true,
        ..Scene::default()
    };
    let look = tiles.look;
    // The render and the encode take the CPU, so they run on a thread of the blocking pool.
    let png = tokio::task::spawn_blocking(move || {
        let picture = render::render(&frame, &fetched.arrived, &scene, look);
        let mut png = Cursor::new(Vec::new());
        DynamicImage::ImageRgb8(picture)
            .write_to(&mut png, ImageFormat::Png)
            .map_err(|error| format!("encode the map: {error}"))?;
        Ok::<_, String>(png.into_inner())
    })
    .await
    .map_err(|error| format!("draw the map: {error}"))??;
    Ok(Picture { png, frame, layer })
}

/// The protected areas of the offline copy in the box of `frame`. None without the copy.
fn area_shapes(offline: Option<&offline::Source>, frame: &MapFrame) -> Vec<geo::MultiPolygon<f64>> {
    let Some(file) = offline.and_then(offline::Source::open) else {
        return Vec::new();
    };
    let south_west = frame.coordinate_at((0.0, f64::from(frame.height)));
    let north_east = frame.coordinate_at((f64::from(frame.width), 0.0));
    let rect = Rect::new(
        (south_west.longitude, south_west.latitude),
        (north_east.longitude, north_east.latitude),
    );
    areas::map_shapes(&file, rect).unwrap_or_else(|error| {
        tracing::warn!("read the areas of the sheet: {error:#}");
        Vec::new()
    })
}

/// The frame of a map of `height_mm` around `points` (`sections::map_box`), one zoom level above
/// the fit, so the tiles shrink and stay sharp on paper, at most `most_zoom`, the highest zoom
/// of the layer. `None` without a point.
pub(super) fn frame(points: &[Coordinate], height_mm: f64, most_zoom: u8) -> Option<MapFrame> {
    let (south_west, north_east) = sections::map_box(points, height_mm)?;
    let size = size(height_mm);
    let (width, height) = size;
    let cells = (u16::try_from(width).ok()?, u16::try_from(height).ok()?);
    let fit = Fit::new(south_west, north_east, cells, (1, 1))?;
    let anchor = Coordinate {
        latitude: f64::midpoint(south_west.latitude, north_east.latitude),
        longitude: f64::midpoint(south_west.longitude, north_east.longitude),
    };
    let fitted = MapFrame::fit(&fit, anchor, size)?;
    if fitted.scale <= 1.0 || fitted.zoom >= most_zoom {
        return Some(fitted);
    }
    Some(MapFrame::around(
        fitted.centre_share(),
        fitted.zoom + 1,
        fitted.scale / 2.0,
        size,
    ))
}
