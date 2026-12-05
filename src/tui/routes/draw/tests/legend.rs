//! The legend of the map colours: `zl` with POIs, with the overlay and with neither, on the tile
//! map and on the braille map.

use tuilibr::{frame::CellSize, pictures::shape::copies::Bitmap};

use super::{pois::with_pois, *};
use crate::map::render::{
    FOOD_COLOR, NATIONAL_PARK_COLOR, NO_NIGHT_COLOR, SIGHTS_COLOR, STAY_AND_GO_COLOR, WATER_COLOR,
};
use crate::model::{Coordinate, MapLayer};

const CELL: CellSize = CellSize {
    width: 8,
    height: 16,
};

/// The screen with the picture of the map in place, so the attribution row shows.
fn with_picture(app: &mut App) -> Terminal<TestBackend> {
    with_picture_of(app, 200)
}

/// The same on a screen of `width` cells, with the column scrolled to its end.
fn with_picture_of(app: &mut App, width: u16) -> Terminal<TestBackend> {
    let mut pictures = PictureCache::new(Start::for_kitty(CELL), true);
    drawn_with(app, &mut pictures, width, 34);
    let spec = app.map.wanted.clone().unwrap();
    pictures.insert_map(Bitmap::Rgb(image::RgbImage::new(
        spec.frame.width,
        spec.frame.height,
    )));
    app.map.rendered(spec, Ok(0), std::time::Instant::now());
    pictures.flush(&mut Vec::new()).unwrap();
    // The attribution and the legend end the column.
    app.detail_scroll = usize::MAX;
    drawn_with(app, &mut pictures, width, 34)
}

fn rgb([red, green, blue]: [u8; 3]) -> Color {
    Color::Rgb(red, green, blue)
}

/// The four POI groups of the legend.
const GROUPS: &str = "● Water  ● Food  ● Sights  ● Stay & go";

/// The colours of the cells with `symbol`, in the order of the screen.
fn colors_of(terminal: &Terminal<TestBackend>, symbol: &str) -> Vec<Color> {
    terminal
        .backend()
        .buffer()
        .content()
        .iter()
        .filter(|cell| cell.symbol() == symbol)
        .filter_map(|cell| cell.style().fg)
        .collect()
}

/// The colours of the four groups.
fn group_colors() -> Vec<Color> {
    [WATER_COLOR, FOOD_COLOR, SIGHTS_COLOR, STAY_AND_GO_COLOR]
        .map(rgb)
        .to_vec()
}

#[test]
fn the_legend_is_hidden_until_g_l() {
    let mut app = with_pois();
    assert!(!screen(&with_picture(&mut app)).contains("● Water"));
    assert!(!screen(&drawn(&mut app, 120, 34)).contains("● Water"));
}

#[test]
fn the_braille_map_names_the_pois_only() {
    let mut app = with_pois();
    app.apply(Action::ToggleLegend);
    let terminal = drawn(&mut app, 120, 34);
    let text = screen(&terminal);
    assert!(text.contains(GROUPS), "{text}");
    assert!(!text.contains("Nature reserve"), "{text}");
    assert_eq!(colors_of(&terminal, "●"), group_colors());
}

#[test]
fn the_tile_map_names_the_pois_and_the_overlay_below_the_picture() {
    let mut app = with_pois();
    app.apply(Action::ToggleLegend);
    let terminal = with_picture(&mut app);
    let text = screen(&terminal);
    assert!(
        text.contains(&format!("{GROUPS}  ■ Nature reserve  ■ National park")),
        "{text}"
    );
    assert!(text.contains("© "), "the attribution stays: {text}");
    assert_eq!(colors_of(&terminal, "●"), group_colors());
    assert_eq!(
        colors_of(&terminal, "■"),
        [rgb(NO_NIGHT_COLOR), rgb(NATIONAL_PARK_COLOR)]
    );
}

#[test]
fn the_overlay_without_pois_and_the_pois_without_the_overlay() {
    let mut app = on_ridge();
    app.apply(Action::ToggleLegend);
    let text = screen(&with_picture(&mut app));
    assert!(text.contains("■ Nature reserve  ■ National park"), "{text}");
    assert!(!text.contains("● Water"), "{text}");
    let mut app = with_pois();
    app.apply(Action::ToggleLegend);
    app.apply(Action::ToggleAreas);
    let text = screen(&with_picture(&mut app));
    assert!(text.contains("● Water"), "{text}");
    assert!(!text.contains("Nature reserve"), "{text}");
}

#[test]
fn without_pois_and_without_the_overlay_the_legend_shows_nothing() {
    let mut app = on_ridge();
    app.apply(Action::ToggleAreas);
    app.apply(Action::ToggleLegend);
    assert!(app.status.text.contains("nothing to name"));
    let text = screen(&with_picture(&mut app));
    assert!(!text.contains("● Water") && !text.contains("■"), "{text}");
}

/// Sets the box of both tracks of the selected adventure.
fn set_box(app: &mut App, south_west: Coordinate, north_east: Coordinate) {
    let id = app.selected().unwrap().id;
    for adventure in app
        .adventures
        .iter_mut()
        .filter(|adventure| adventure.id == id)
    {
        for track in &mut adventure.tracks {
            track.stats.south_west = south_west;
            track.stats.north_east = north_east;
        }
    }
}

#[test]
fn below_zoom_8_the_legend_names_no_overlay_colour() {
    let mut app = with_pois();
    set_box(
        &mut app,
        Coordinate {
            latitude: 47.5,
            longitude: 6.0,
        },
        Coordinate {
            latitude: 54.5,
            longitude: 14.5,
        },
    );
    app.apply(Action::ToggleLegend);
    let text = screen(&with_picture(&mut app));
    assert!(text.contains("areas from zoom 8"), "{text}");
    assert!(text.contains("● Water"), "{text}");
    assert!(!text.contains("Nature reserve"), "{text}");
}

#[test]
fn the_legend_never_cuts_the_attribution() {
    let mut app = with_pois();
    let id = app.selected().unwrap().id;
    for adventure in app
        .adventures
        .iter_mut()
        .filter(|adventure| adventure.id == id)
    {
        adventure.map_layer = MapLayer::BasemapDe;
    }
    let without = screen(&with_picture_of(&mut app, 120));
    let row = without
        .lines()
        .find(|row| row.contains("GeoBasis-DE"))
        .unwrap();
    let (_, tail) = row.split_once('©').unwrap();
    let credit = format!("©{}", tail.trim_end_matches(['│', ' ']));
    app.apply(Action::ToggleLegend);
    let text = screen(&with_picture_of(&mut app, 120));
    assert!(text.contains(&credit), "{text}");
    // The legend needs more cells than the row has left, so it stays out.
    assert!(!text.contains("● Water"), "{text}");
}
