//! The legend of the map colours in the bottom border of the Map box: with POIs, with the
//! overlay and with neither, on the tile map and on the braille map, and its toggle `zl`.
//! The tests set `App::legend`, because the legend is off at the start.

use tuilibr::{frame::CellSize, pictures::shape::copies::Bitmap};

use super::{pois::with_pois, *};
use crate::model::{Coordinate, MapLayer};

const CELL: CellSize = CellSize {
    width: 8,
    height: 16,
};

/// The screen with the picture of the map in place, at the top of the column.
fn with_picture(app: &mut App) -> Terminal<TestBackend> {
    with_picture_of(app, 200, 0)
}

/// The same on a screen of `width` cells, with the column scrolled to `scroll`.
fn with_picture_of(app: &mut App, width: u16, scroll: usize) -> Terminal<TestBackend> {
    let mut pictures = PictureCache::new(Start::for_kitty(CELL), true);
    drawn_with(app, &mut pictures, width, 34);
    let spec = app.map.wanted.clone().unwrap();
    pictures.insert_map(Bitmap::Rgb(image::RgbImage::new(
        spec.frame.width,
        spec.frame.height,
    )));
    app.map.rendered(spec, Ok(0), std::time::Instant::now());
    pictures.flush(&mut Vec::new()).unwrap();
    app.detail_scroll = scroll;
    let terminal = drawn_with(app, &mut pictures, width, 34);
    app.detail_scroll = 0;
    terminal
}

/// The four POI groups of the legend.
const GROUPS: &str = "● Water  ● Food  ● Sights  ● Stay & go";

/// The two tracks of the ridge trip.
const TRACKS: &str = "━ planned  ━ tracked";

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
    PoiGroup::ALL.map(poi_color).to_vec()
}

/// The row of the screen that holds `text`.
fn row_with(terminal: &Terminal<TestBackend>, text: &str) -> String {
    rows(terminal)
        .into_iter()
        .find(|row| row.contains(text))
        .unwrap_or_default()
}

#[test]
fn the_legend_shows_in_the_bottom_border_of_the_map_after_z_l() {
    let mut app = with_pois();
    assert!(!screen(&with_picture(&mut app)).contains("● Water"));
    app.apply(Action::ToggleLegend);
    let terminal = with_picture(&mut app);
    let row = row_with(&terminal, GROUPS);
    // The bottom border of the Map box: the corner, the line, then the legend.
    assert!(row.contains("╰─"), "{row}");
    assert!(row.contains(&format!("─ {TRACKS}  {GROUPS}")), "{row}");
    assert!(row.contains(" ─╯"), "{row}");
    app.apply(Action::ToggleLegend);
    assert!(!screen(&with_picture(&mut app)).contains("● Water"));
    assert!(!screen(&drawn(&mut app, 120, 34)).contains(TRACKS));
}

#[test]
fn the_braille_map_names_the_tracks_and_the_pois() {
    let mut app = with_pois();
    app.legend = true;
    let terminal = drawn(&mut app, 120, 34);
    let row = row_with(&terminal, GROUPS);
    assert!(row.contains(&format!("{TRACKS}  {GROUPS}")), "{row}");
    assert!(row.contains("╰─"), "{row}");
    assert!(!screen(&terminal).contains("Protected area"));
    // The legend ends the screen, after the dots of the braille map.
    assert!(colors_of(&terminal, "●").ends_with(&group_colors()));
}

#[test]
fn the_tile_map_names_the_pois_and_the_overlay() {
    let mut app = with_pois();
    app.legend = true;
    let terminal = with_picture(&mut app);
    let text = screen(&terminal);
    assert!(
        text.contains(&format!("{GROUPS}  ■ Protected area")),
        "{text}"
    );
    // The tile map is a picture, so only the legend draws the dots of the groups.
    assert_eq!(colors_of(&terminal, "●"), group_colors());
    assert_eq!(colors_of(&terminal, "■"), [AREA_COLOR]);
}

#[test]
fn the_overlay_without_pois_and_the_pois_without_the_overlay() {
    let mut app = on_ridge();
    app.legend = true;
    let text = screen(&with_picture(&mut app));
    assert!(
        text.contains(&format!("{TRACKS}  ■ Protected area")),
        "{text}"
    );
    assert!(!text.contains("● Water"), "{text}");
    let mut app = with_pois();
    app.legend = true;
    app.apply(Action::ToggleAreas);
    let text = screen(&with_picture(&mut app));
    assert!(text.contains("● Water"), "{text}");
    assert!(!text.contains("Protected area"), "{text}");
}

#[test]
fn the_marked_routes_join_the_legend_and_the_credit() {
    let mut app = on_ridge();
    app.legend = true;
    app.apply(Action::ToggleAreas);
    app.apply(Action::ToggleTrails);
    let text = screen(&with_picture(&mut app));
    assert!(
        text.contains(&format!("{TRACKS}  ┅ Hiking routes")),
        "{text}"
    );
    // The licence of the routes asks for their credit on the map, in the last row of the column.
    let end = screen(&with_picture_of(&mut app, 200, usize::MAX));
    assert!(end.contains("routes © waymarkedtrails.org"), "{end}");
}

#[test]
fn without_pois_and_without_the_overlay_the_legend_names_the_tracks() {
    let mut app = on_ridge();
    app.legend = true;
    app.apply(Action::ToggleAreas);
    let terminal = with_picture(&mut app);
    let row = row_with(&terminal, TRACKS);
    assert!(row.contains(&format!("─ {TRACKS} ─╯")), "{row}");
    let text = screen(&terminal);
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
    app.legend = true;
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
    let text = screen(&with_picture(&mut app));
    assert!(text.contains("● Water"), "{text}");
    assert!(!text.contains("Protected area"), "{text}");
    let end = screen(&with_picture_of(&mut app, 200, usize::MAX));
    assert!(end.contains("areas from zoom 8"), "{end}");
}

#[test]
fn a_narrow_map_box_shows_no_legend_and_keeps_its_border() {
    let mut app = with_pois();
    app.legend = true;
    app.adventures
        .iter_mut()
        .for_each(|adventure| adventure.map_layer = MapLayer::CyclOsm);
    let terminal = with_picture_of(&mut app, 90, 0);
    let text = screen(&terminal);
    // The legend needs more cells than the border has, so it stays out.
    assert!(!text.contains("● Water"), "{text}");
    assert!(
        rows(&terminal).iter().any(|row| row.contains("╰──")),
        "{text}"
    );
}

#[test]
fn each_poi_group_has_its_own_colour_apart_from_the_tracks_and_the_areas() {
    let colors = group_colors();
    for (index, color) in colors.iter().enumerate() {
        assert!(!colors[index + 1..].contains(color), "{color:?}");
        assert!(
            ![
                track_color(TrackKind::Tracked),
                track_color(TrackKind::Planned),
                AREA_COLOR
            ]
            .contains(color),
            "{color:?}"
        );
    }
}
