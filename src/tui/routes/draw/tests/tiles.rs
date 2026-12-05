//! The tile map in a terminal with the Kitty graphics protocol: the braille map until the
//! picture comes, the picture on the box, the attribution and the error below the box.

use std::time::Instant;

use image::RgbImage;
use tuilibr::{frame::CellSize, pictures::shape::copies::Bitmap};

use super::*;
use crate::{
    map::MapSpec,
    model::{Coordinate, MapLayer},
};

/// The cells of the tests: 8 × 16 pixels.
const CELL: CellSize = CellSize {
    width: 8,
    height: 16,
};

pub(super) fn kitty() -> PictureCache {
    PictureCache::new(Start::for_kitty(CELL), true)
}

/// Draws the ridge one time and gives the spec of the picture that the draw asks for.
pub(super) fn wanted(app: &mut App, pictures: &mut PictureCache) -> MapSpec {
    drawn_with(app, pictures, 100, 34);
    app.map.wanted.clone().unwrap()
}

/// The task of `spec` ended with a picture.
pub(super) fn rendered(app: &mut App, pictures: &mut PictureCache, spec: &MapSpec) {
    pictures.insert_map(Bitmap::Rgb(RgbImage::new(
        spec.frame.width,
        spec.frame.height,
    )));
    app.map.rendered(spec.clone(), Ok(0), Instant::now());
}

/// The escape sequences that the next flush sends, with the crop of the map.
pub(super) fn placement(pictures: &mut PictureCache) -> String {
    let mut out = Vec::new();
    pictures.flush(&mut out).unwrap();
    String::from_utf8(out).unwrap()
}

/// `true` when a braille dot shows in `area`. The profile below the map has dots too.
fn has_dots(terminal: &Terminal<TestBackend>, area: Rect) -> bool {
    let buffer = terminal.backend().buffer();
    area.positions().any(|position| {
        buffer[position]
            .symbol()
            .chars()
            .next()
            .is_some_and(|character| ('\u{2801}'..='\u{28ff}').contains(&character))
    })
}

#[test]
fn until_the_picture_comes_the_braille_map_shows_and_the_app_asks_for_it() {
    let mut app = on_ridge();
    let mut pictures = kitty();
    let terminal = drawn_with(&mut app, &mut pictures, 100, 34);
    let spec = app.map.wanted.clone().unwrap();
    let cells = Rect::new(0, 0, 100, 34);
    assert!(has_dots(&terminal, cells));
    assert_eq!(spec.layer, MapLayer::OsmStandard);
    let last = spec.strokes.last().unwrap();
    assert_eq!(last.kind, TrackKind::Tracked);
    assert!(last.bright && last.marked);
    assert_eq!(app.map.next_load(Instant::now()), Some(&spec));
    assert_eq!(pictures.placed_map(), None);
    let text = end_screen(&mut app, &mut pictures);
    assert!(text.contains("Loading the OSM Standard tiles…"), "{text}");
}

/// The braille cells of the box of the map, row by row.
fn map_dots(app: &mut App, pictures: &mut PictureCache) -> Vec<String> {
    let terminal = drawn_with(app, pictures, 100, 34);
    let drawn = app.map_view.drawn.unwrap().visible;
    let buffer = terminal.backend().buffer();
    drawn
        .rows()
        .map(|row| row.positions().map(|cell| buffer[cell].symbol()).collect())
        .collect()
}

#[test]
fn until_the_zoomed_picture_comes_the_braille_map_shows_the_zoomed_box() {
    let mut app = on_ridge();
    app.pane = Pane::Details;
    let mut pictures = kitty();
    let fit = map_dots(&mut app, &mut pictures);
    app.apply(Action::ZoomIn);
    app.apply(Action::ZoomIn);
    let zoomed = map_dots(&mut app, &mut pictures);
    assert_ne!(zoomed, fit);
    // The zoomed track runs past the top and the bottom of the box. The fit keeps a padding.
    let dots = |row: &String| {
        row.chars()
            .any(|character| ('\u{2801}'..='\u{28ff}').contains(&character))
    };
    let ends = |rows: &[String]| dots(&rows[0]) && dots(&rows[rows.len() - 1]);
    assert!(ends(&zoomed) && !ends(&fit), "{fit:#?}\n{zoomed:#?}");
}

#[test]
fn the_picture_fills_the_box_and_the_attribution_shows_below() {
    let mut app = on_ridge();
    let mut pictures = kitty();
    let spec = wanted(&mut app, &mut pictures);
    rendered(&mut app, &mut pictures, &spec);
    pictures.flush(&mut Vec::new()).unwrap();
    let terminal = drawn_with(&mut app, &mut pictures, 100, 34);
    let cells = pictures.placed_map().unwrap();
    // The picture has a margin around the box, and the box shows its middle.
    let (margin_x, margin_y) = app.map_view.drawn.unwrap().margin;
    assert!(margin_x > 0 && margin_y > 0);
    assert_eq!(
        (
            u32::from(cells.width + 2 * margin_x) * 8,
            u32::from(cells.height + 2 * margin_y) * 16
        ),
        (spec.frame.width, spec.frame.height)
    );
    let crop = format!(
        "x={},y={},w={},h={}",
        margin_x * 8,
        margin_y * 16,
        cells.width * 8,
        cells.height * 16
    );
    assert!(placement(&mut pictures).contains(&crop), "{crop}");
    assert!(!has_dots(&terminal, cells));
    assert_eq!(app.map.wanted.as_ref(), Some(&spec));
    assert_eq!(app.map.next_load(Instant::now()), None);
    // The ridge lies in Germany, so the overlay of the BfN shows and names its source. The
    // attribution ends the column, also when the map scrolled out of view.
    assert!(spec.overlay);
    let text = end_screen(&mut app, &mut pictures);
    assert!(
        text.contains("© OSM contributors · © Bundesamt für Naturschutz (BfN) 2025"),
        "{text}"
    );
    assert_eq!(app.map_view.drawn, None);
    // Another view is another picture, so the braille map shows until it comes.
    app.apply(Action::NextView);
    pictures.flush(&mut Vec::new()).unwrap();
    drawn_with(&mut app, &mut pictures, 100, 34);
    assert_eq!(pictures.placed_map(), None);
    let planned = app.map.wanted.clone().unwrap();
    assert_eq!(planned.strokes.last().unwrap().kind, TrackKind::Planned);
    assert!(!planned.strokes[0].bright);
}

#[test]
fn z_a_hides_the_overlay_and_its_attribution() {
    let mut app = on_ridge();
    app.apply(Action::ToggleAreas);
    assert_eq!(app.status.text, "protected areas: hidden on the map");
    let mut pictures = kitty();
    let spec = wanted(&mut app, &mut pictures);
    assert!(!spec.overlay);
    rendered(&mut app, &mut pictures, &spec);
    pictures.flush(&mut Vec::new()).unwrap();
    let text = end_screen(&mut app, &mut pictures);
    assert!(!text.contains("BfN"), "{text}");
    // The attribution is the last line of the column, after a free row. It does not stick to
    // the bottom of the pane while the column scrolls.
    let rows: Vec<&str> = text.lines().collect();
    let credit = rows
        .iter()
        .position(|row| row.contains("© OpenStreetMap contributors"))
        .unwrap();
    assert!(rows[credit + 1].ends_with('╯'), "{text}");
    assert_eq!(rows[credit - 1].trim_matches(['│', ' ']), "", "{text}");
    let top = screen(&drawn_with(&mut app, &mut pictures, 100, 34));
    assert!(!top.contains("© OpenStreetMap contributors"), "{top}");
    app.apply(Action::ToggleAreas);
    assert_eq!(app.status.text, "protected areas: shown on the map");
}

#[test]
fn below_zoom_8_the_overlay_stays_out_and_the_attribution_says_from_which_zoom() {
    let mut app = on_ridge();
    let id = app.selected().unwrap().id;
    // The box of both tracks grows to most of Germany, so the map takes a small zoom.
    let adventure = app
        .adventures
        .iter_mut()
        .find(|adventure| adventure.id == id)
        .unwrap();
    for track in &mut adventure.tracks {
        track.stats.south_west = Coordinate {
            latitude: 47.5,
            longitude: 6.0,
        };
        track.stats.north_east = Coordinate {
            latitude: 54.5,
            longitude: 14.5,
        };
    }
    let mut pictures = kitty();
    let spec = wanted(&mut app, &mut pictures);
    assert!(spec.frame.zoom < 8, "{}", spec.frame.zoom);
    assert!(!spec.overlay);
    rendered(&mut app, &mut pictures, &spec);
    pictures.flush(&mut Vec::new()).unwrap();
    let text = end_screen(&mut app, &mut pictures);
    assert!(
        text.contains("© OpenStreetMap contributors · BfN areas from zoom 8"),
        "{text}"
    );
    // Without `za`, the map says nothing about the zoom.
    app.apply(Action::ToggleAreas);
    let spec = wanted(&mut app, &mut pictures);
    rendered(&mut app, &mut pictures, &spec);
    pictures.flush(&mut Vec::new()).unwrap();
    let text = end_screen(&mut app, &mut pictures);
    assert!(text.contains("© OpenStreetMap contributors"), "{text}");
    assert!(!text.contains("zoom"), "{text}");
}

#[test]
fn basemap_de_names_the_bkg_with_the_year_of_the_clock() {
    let mut app = on_ridge();
    let id = app.selected().unwrap().id;
    for adventure in &mut app.adventures {
        if adventure.id == id {
            adventure.map_layer = MapLayer::BasemapDe;
        }
    }
    let mut pictures = kitty();
    let spec = wanted(&mut app, &mut pictures);
    assert_eq!(spec.layer, MapLayer::BasemapDe);
    rendered(&mut app, &mut pictures, &spec);
    pictures.flush(&mut Vec::new()).unwrap();
    let text = end_screen(&mut app, &mut pictures);
    assert!(
        text.contains("© GeoBasis-DE / BKG (1970) CC BY 4.0, modified"),
        "{text}"
    );
}

#[test]
fn a_failed_picture_says_why_and_keeps_the_braille_map() {
    let mut app = on_ridge();
    let mut pictures = kitty();
    let spec = wanted(&mut app, &mut pictures);
    app.map.loading = Some(spec.clone());
    app.map.rendered(
        spec,
        Err("request a tile: HTTP status 503".to_owned()),
        Instant::now(),
    );
    assert_eq!(app.map.loading, None);
    let terminal = drawn_with(&mut app, &mut pictures, 100, 34);
    assert!(!dot_colors(&terminal).is_empty());
    let text = end_screen(&mut app, &mut pictures);
    assert!(
        text.contains("The OSM Standard tiles do not load: request a tile"),
        "{text}"
    );
    assert_eq!(app.map.next_load(Instant::now()), None);
}

#[test]
fn the_help_hides_the_picture() {
    let mut app = on_ridge();
    let mut pictures = kitty();
    let spec = wanted(&mut app, &mut pictures);
    rendered(&mut app, &mut pictures, &spec);
    pictures.flush(&mut Vec::new()).unwrap();
    app.apply(Action::Help);
    drawn_with(&mut app, &mut pictures, 100, 34);
    assert_eq!(pictures.placed_map(), None);
}

#[test]
fn without_pictures_the_box_takes_the_whole_area_and_asks_for_nothing() {
    let mut app = on_ridge();
    let terminal = drawn(&mut app, 100, 34);
    let text = screen(&terminal);
    assert!(!text.contains("OpenStreetMap"), "{text}");
    assert!(!text.contains("Loading the OSM Standard"), "{text}");
    assert_eq!(app.map.wanted, None);
}
