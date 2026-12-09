//! The picture of the map, pure: the tiles side by side, softened toward a pale grey, the
//! overlays of the protected areas, then the tiles grow to the picture by the scale of the
//! frame. Over them come the tracks with anti-aliasing, each line with its own alpha. The track
//! on top gets a white edge and the marks of its start and its end. A dim track has no edge.
//! All edges come before the lines, so the line below shows through a track on top. The POIs
//! come last, as dots in the colour of their group in a dark ring, so they stand out on the pale
//! tiles.

mod strokes;
#[cfg(test)]
mod tests;

use image::{DynamicImage, ImageFormat, Rgb, RgbImage, Rgba, RgbaImage, imageops};
use tiny_skia::{Color, FilterQuality, IntSize, Pixmap, PixmapPaint, Transform};

use self::strokes::{dot, fill_area, mark_ends, point, stroke_edge, stroke_line};
use super::{
    Pin,
    tiles::{Canvas, MapFrame, Placed},
};
use crate::model::{Coordinate, PoiGroup};

/// The colour under a tile that is missing, does not decode or is transparent.
const BACKGROUND: [u8; 3] = [0xe8, 0xe6, 0xe1];

/// The white of the edges and the marks.
const WHITE: [u8; 3] = [0xff, 0xff, 0xff];

/// The widths of the lines in pixels of the picture.
const EDGE_WIDTH: f32 = 8.0;
const BRIGHT_WIDTH: f32 = 5.0;
const DIM_WIDTH: f32 = 4.0;

/// The radius of the marks of the start and the end.
const MARK_RADIUS: f32 = 5.5;

/// The radius of a POI, and of the POI in the centre of the map after Enter.
const PIN_RADIUS: f32 = 4.0;
const FOCUSED_PIN_RADIUS: f32 = 6.0;

/// How much colour the tiles keep, so the tracks stand out from the map.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Look {
    /// The share of the colour that stays, from 0.0 (grey) to 1.0 (the colours of the server).
    pub(crate) saturation: f64,
    /// The blend toward white, from 0.0 (the tiles of the server) to 1.0 (white).
    pub(crate) fade: f64,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            saturation: 0.45,
            fade: 0.35,
        }
    }
}

/// The colour of one pixel of a tile with `look`: first toward its grey (Rec. 709 luma), then
/// toward white.
pub(crate) fn soften([red, green, blue]: [u8; 3], look: Look) -> [u8; 3] {
    let channels = [red, green, blue].map(f64::from);
    let grey = 0.2126 * channels[0] + 0.7152 * channels[1] + 0.0722 * channels[2];
    channels.map(|channel| {
        let colour = grey + look.saturation * (channel - grey);
        let faded = colour + look.fade * (255.0 - colour);
        u8::try_from(tuilibr::cells::round_to_u16(faded.clamp(0.0, 255.0))).unwrap_or(u8::MAX)
    })
}

/// One track over the map.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TrackLine {
    /// The segments of the track. Two segments do not join.
    pub(crate) lines: Vec<Vec<Coordinate>>,
    pub(crate) color: [u8; 3],
    /// The opacity of the line, so a track or the map below shows through it.
    pub(crate) alpha: u8,
    /// A bright track is the track on top. It gets a white edge and a wider line.
    pub(crate) bright: bool,
    /// The track on top gets the marks of the start and the end.
    pub(crate) marked: bool,
}

/// The tiles of a transparent layer over the map, such as the WMS of the BfN. Each pixel takes
/// `color` with its own alpha times `strength`, so the layer shows its shapes in one colour.
/// Without `color`, each pixel keeps its own colour, as the routes of Waymarked Trails do.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Overlay {
    pub(crate) tiles: Vec<(Placed, Vec<u8>)>,
    pub(crate) color: Option<[u8; 3]>,
    /// The alpha of a full pixel, from 0.0 to 1.0.
    pub(crate) strength: f64,
}

/// What the map draws over the tiles, from the bottom up.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Scene {
    /// The overlay of the BfN WMS, when no offline file gives `areas`, then the routes of
    /// Waymarked Trails, so the areas do not tint the routes.
    pub(crate) overlays: Vec<Overlay>,
    /// The protected areas of the offline file in the box of the picture.
    pub(crate) areas: Vec<geo::MultiPolygon<f64>>,
    /// The tracks in their order, so the last track is on top.
    pub(crate) tracks: Vec<TrackLine>,
    /// The POIs along the track on top.
    pub(crate) pins: Vec<Pin>,
    /// The fill of the POIs of each group, in the order of `PoiGroup::ALL`, and the ring around
    /// each POI. The session takes them from the terminal palette.
    pub(crate) poi_colors: [[u8; 3]; 4],
    pub(crate) pin_ring: [u8; 3],
    /// The one colour of all protected areas of the overlay.
    pub(crate) area_color: [u8; 3],
    /// The sheet on paper: the tracks, their marks and the POIs are `WIDE` times as wide.
    pub(crate) wide: bool,
    /// The marker of the profile and its fill. It takes the ring of the POIs.
    pub(crate) marker: Option<Coordinate>,
    pub(crate) marker_color: [u8; 3],
}

/// The radius of the marker of the profile.
const MARKER_RADIUS: f32 = 3.5;

/// The factor of the lines and the marks of the tracks and of the POIs on the sheet on paper.
const WIDE: f32 = 2.5;

/// The picture of `frame`: the tiles at their places, softened with `look`, the overlays, the
/// growth by the scale of the frame, then the tracks. The tracks keep their
/// colours.
pub(crate) fn render(
    frame: &MapFrame,
    tiles: &[(Placed, Vec<u8>)],
    scene: &Scene,
    look: Look,
) -> RgbImage {
    let canvas = frame.canvas();
    let mut base = place_tiles(canvas, tiles);
    for pixel in base.pixels_mut() {
        pixel.0 = soften(pixel.0, look);
    }
    for overlay in &scene.overlays {
        tint(&mut base, canvas, overlay);
    }
    let Some(mut pixmap) = grown(frame, canvas, &base, soften(BACKGROUND, look)) else {
        return RgbImage::new(frame.width, frame.height);
    };
    for area in &scene.areas {
        fill_area(&mut pixmap, frame, area, scene.area_color);
    }
    let factor = if scene.wide { WIDE } else { 1.0 };
    // All edges go first, so a track on top lets the line below show through its alpha.
    for track in scene.tracks.iter().filter(|track| track.bright) {
        stroke_edge(&mut pixmap, frame, track, factor);
    }
    for track in &scene.tracks {
        stroke_line(&mut pixmap, frame, track, factor);
    }
    for track in scene.tracks.iter().filter(|track| track.marked) {
        mark_ends(&mut pixmap, frame, track, factor);
    }
    for pin in &scene.pins {
        // On the sheet the dots grow with the tracks, else the wide line hides them.
        let radius = factor
            * if pin.focused {
                FOCUSED_PIN_RADIUS
            } else {
                PIN_RADIUS
            };
        let index = PoiGroup::ALL
            .iter()
            .position(|&group| group == pin.group)
            .unwrap_or_default();
        dot(
            &mut pixmap,
            point(frame, pin.at),
            radius,
            (scene.poi_colors[index], scene.pin_ring),
        );
    }
    // The marker goes over the POIs, so it shows also on a POI.
    if let Some(at) = scene.marker {
        dot(
            &mut pixmap,
            point(frame, at),
            MARKER_RADIUS,
            (scene.marker_color, scene.pin_ring),
        );
    }
    let mut picture = RgbImage::new(frame.width, frame.height);
    for (pixel, color) in picture.pixels_mut().zip(pixmap.pixels()) {
        *pixel = Rgb([color.red(), color.green(), color.blue()]);
    }
    picture
}

/// Blends the tiles of `overlay` over the canvas in its colour, else in the colours of its
/// tiles.
fn tint(base: &mut RgbImage, canvas: Canvas, overlay: &Overlay) {
    let mut layer = RgbaImage::new(canvas.width, canvas.height);
    for (placed, bytes) in &overlay.tiles {
        match image::load_from_memory_with_format(bytes, ImageFormat::Png) {
            Ok(tile) => imageops::overlay(&mut layer, &tile.to_rgba8(), placed.left, placed.top),
            Err(error) => tracing::warn!(%error, tile = ?placed.tile, "decode an overlay tile"),
        }
    }
    for (pixel, over) in base.pixels_mut().zip(layer.pixels()) {
        let share = f64::from(over[3]) / 255.0 * overlay.strength;
        if share <= 0.0 {
            continue;
        }
        let color = overlay.color.unwrap_or([over[0], over[1], over[2]]);
        for (channel, color) in pixel.0.iter_mut().zip(color) {
            let mixed = f64::from(*channel) * (1.0 - share) + f64::from(color) * share;
            *channel = u8::try_from(tuilibr::cells::round_to_u16(mixed.clamp(0.0, 255.0)))
                .unwrap_or(u8::MAX);
        }
    }
}

/// The canvas grown to the picture by the scale of the frame, on `background`. At the scale
/// 1.0 and a whole offset, the pixels stay as they are.
#[expect(
    clippy::cast_possible_truncation,
    reason = "a pixel and a scale of a picture on a screen fit an f32"
)]
fn grown(frame: &MapFrame, canvas: Canvas, base: &RgbImage, background: [u8; 3]) -> Option<Pixmap> {
    let source_size = IntSize::from_wh(base.width(), base.height())?;
    let rgba = base
        .pixels()
        .flat_map(|pixel| [pixel[0], pixel[1], pixel[2], 0xff])
        .collect();
    let source = Pixmap::from_vec(rgba, source_size)?;
    let mut pixmap = Pixmap::new(frame.width, frame.height)?;
    let [red, green, blue] = background;
    pixmap.fill(Color::from_rgba8(red, green, blue, 0xff));
    let shift_x = (canvas.left as f64 - frame.left) * frame.scale;
    let shift_y = (canvas.top as f64 - frame.top) * frame.scale;
    let whole = |value: f64| (value - value.round()).abs() < 1e-9;
    let quality = if (frame.scale - 1.0).abs() < 1e-9 && whole(shift_x) && whole(shift_y) {
        FilterQuality::Nearest
    } else {
        FilterQuality::Bicubic
    };
    let paint = PixmapPaint {
        quality,
        ..PixmapPaint::default()
    };
    let scale = frame.scale as f32;
    let transform = Transform::from_row(scale, 0.0, 0.0, scale, shift_x as f32, shift_y as f32);
    pixmap.draw_pixmap(0, 0, source.as_ref(), &paint, transform, None);
    Some(pixmap)
}

/// The tiles at their places over the background. A transparent pixel of a tile shows the
/// background.
fn place_tiles(canvas: Canvas, tiles: &[(Placed, Vec<u8>)]) -> RgbImage {
    let [red, green, blue] = BACKGROUND;
    let mut canvas =
        RgbaImage::from_pixel(canvas.width, canvas.height, Rgba([red, green, blue, 0xff]));
    for (placed, bytes) in tiles {
        match image::load_from_memory_with_format(bytes, ImageFormat::Png) {
            Ok(tile) => imageops::overlay(&mut canvas, &tile.to_rgba8(), placed.left, placed.top),
            Err(error) => tracing::warn!(%error, tile = ?placed.tile, "decode a map tile"),
        }
    }
    DynamicImage::ImageRgba8(canvas).to_rgb8()
}
