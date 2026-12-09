//! The zoom, the pan and the crop of the tile map: the crop of a scrolled map, `+`, `-` and
//! `0`, Ctrl and the wheel at the pointer, the drag that moves the crop, and the profile of the
//! part of the track inside the box.

use std::time::Instant;

use crossterm::event::{KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::Position;

use super::{
    tiles::{kitty, placement, rendered, wanted},
    *,
};
use crate::{
    map::{MapSpec, tiles::MAX_ZOOM},
    model::{AdventureId, Coordinate, MapLayer},
    tui::routes::app::{MapView, PoiFocus},
};

fn event(kind: MouseEventKind, at: Position, modifiers: KeyModifiers) -> MouseEvent {
    MouseEvent {
        kind,
        column: at.x,
        row: at.y,
        modifiers,
    }
}

fn press(app: &mut App, kind: MouseEventKind, at: Position) {
    app.mouse(event(kind, at, KeyModifiers::NONE));
}

/// The ridge with its picture in the store, drawn one time with the picture, and the crop of
/// that draw.
fn shown() -> (App, PictureCache, MapSpec, [u32; 4]) {
    let mut app = on_ridge();
    let mut pictures = kitty();
    let spec = wanted(&mut app, &mut pictures);
    rendered(&mut app, &mut pictures, &spec);
    placement(&mut pictures);
    drawn_with(&mut app, &mut pictures, 100, 34);
    let crop = crop_of(&mut pictures);
    (app, pictures, spec, crop)
}

/// The crop `[x, y, width, height]` that the next flush sends for the map.
fn crop_of(pictures: &mut PictureCache) -> [u32; 4] {
    let out = placement(pictures);
    let (_, crop) = out
        .split_once(",x=")
        .unwrap_or_else(|| panic!("no crop in {out:?}"));
    let mut values = crop.split(['=', ',']).step_by(2).map(|value| {
        let digits: String = value.chars().take_while(char::is_ascii_digit).collect();
        digits.parse().unwrap()
    });
    std::array::from_fn(|_| values.next().unwrap())
}

/// A cell inside the box of the map.
fn on_map(app: &App) -> Position {
    let visible = app.map_view.drawn.unwrap().visible;
    Position::new(visible.x + 20, visible.y + 3)
}

/// A POI of `adventure` in the centre of the map.
fn focus(adventure: AdventureId) -> PoiFocus {
    PoiFocus {
        adventure,
        osm_id: "node/1".to_owned(),
        at_m: 0,
        at: Coordinate {
            latitude: 50.6,
            longitude: 10.7,
        },
    }
}

fn close(actual: f64, expected: f64) {
    assert!((actual - expected).abs() < 1e-9, "{actual} != {expected}");
}

#[test]
fn a_scroll_into_the_map_cuts_the_top_rows_of_the_picture() {
    let (mut app, mut pictures, spec, [x, y, width, height]) = shown();
    let whole = app.map_view.drawn.unwrap();
    // The box of the map starts at the top of the column, so a scroll of 3 cuts its top border
    // and the two top rows of the map.
    app.detail_scroll = 3;
    drawn_with(&mut app, &mut pictures, 100, 34);
    let cut = app.map_view.drawn.unwrap();
    assert_eq!(cut.visible.y, whole.visible.y - 1);
    assert_eq!(cut.visible.height, whole.visible.height - 2);
    assert_eq!(pictures.placed_map(), Some(cut.visible));
    assert_eq!(crop_of(&mut pictures), [x, y + 32, width, height - 32]);
    // The scroll moves only the crop, so the picture needs no task.
    assert_eq!(app.map.wanted.as_ref(), Some(&spec));
}

#[test]
fn the_braille_map_has_no_zoom_and_zero_still_leaves_the_poi_box() {
    let mut app = on_ridge();
    drawn(&mut app, 100, 34);
    assert_eq!(app.map_view.drawn, None);
    app.pane = Pane::Details;
    app.apply(Action::ZoomIn);
    assert_eq!(app.map_view.steps, 0);
    assert!(
        app.status
            .error
            .as_ref()
            .is_some_and(|error| error.contains("zoom"))
    );
    app.status.clear();
    app.poi_focus = Some(focus(app.selected().unwrap().id));
    app.apply(Action::FitMap);
    assert_eq!(app.poi_focus, None);
    assert_eq!(app.status.error, None);
    assert_eq!(app.status.text, "map: the whole track");
}

#[test]
fn a_drag_during_the_pick_of_a_merge_keeps_the_focus_on_the_list() {
    let (mut app, _, _, _) = shown();
    let at = on_map(&app);
    app.map_view.drag = Some(at);
    app.overlay = Some(Overlay::Merge(app.selected().unwrap().id));
    let to = Position::new(at.x + 1, at.y);
    press(&mut app, MouseEventKind::Drag(MouseButton::Left), to);
    press(&mut app, MouseEventKind::Up(MouseButton::Left), to);
    assert_eq!(app.pane, Pane::Adventures);
    assert!(app.map_view.centre.is_some());
}

#[test]
fn an_axis_without_a_margin_waits_while_the_other_axis_moves() {
    let (mut app, _, _, _) = shown();
    let at = on_map(&app);
    let drawn = app.map_view.drawn.as_mut().unwrap();
    drawn.margin = (4, 0);
    press(&mut app, MouseEventKind::Down(MouseButton::Left), at);
    let across = Position::new(at.x + 2, at.y);
    press(&mut app, MouseEventKind::Drag(MouseButton::Left), across);
    assert_eq!((app.map_view.pan, app.map_view.centre), ((2, 0), None));
    // A move on the axis without a margin takes the new centre at once.
    let down = Position::new(at.x + 2, at.y + 1);
    press(&mut app, MouseEventKind::Drag(MouseButton::Left), down);
    assert_eq!(app.map_view.pan, (0, 0));
    assert!(app.map_view.centre.is_some());
}

#[test]
fn equals_and_minus_zoom_one_level_between_zoom_0_and_the_highest_zoom() {
    let (mut app, mut pictures, spec, _) = shown();
    let cells = app.map_view.drawn.unwrap().cells;
    // The keys zoom only in the details pane.
    assert_eq!(app.pane, Pane::Adventures);
    app.apply(Action::ZoomIn);
    assert_eq!(app.map_view.steps, 0);
    app.pane = Pane::Details;
    app.apply(Action::ZoomIn);
    assert_eq!(app.map_view.steps, 1);
    let closer = wanted(&mut app, &mut pictures);
    assert_eq!(closer.frame.zoom, spec.frame.zoom + 1);
    // Until the closer picture comes, the old one shows the half of its box.
    let [_, _, width, height] = crop_of(&mut pictures);
    assert_eq!(
        [width, height],
        [u32::from(cells.0) * 4, u32::from(cells.1) * 8]
    );
    for _ in 0..30 {
        app.apply(Action::ZoomIn);
    }
    assert_eq!(
        app.map_view.steps,
        i8::try_from(MAX_ZOOM - spec.frame.zoom).unwrap()
    );
    assert_eq!(wanted(&mut app, &mut pictures).frame.zoom, MAX_ZOOM);
    // `zm` to TopPlusOpen lowers the zoom to its highest level, and `=` stops there.
    let mut adventures = app.adventures.clone();
    let selected = app.selected().unwrap().id;
    for adventure in &mut adventures {
        adventure.map_layer = MapLayer::TopPlusOpen;
    }
    app.layer_stored(adventures, selected);
    app.apply(Action::ZoomIn);
    assert_eq!(wanted(&mut app, &mut pictures).frame.zoom, 18);
    // `-` goes below the fit down to zoom 0, so the map can show more than the track.
    for _ in 0..30 {
        app.apply(Action::ZoomOut);
    }
    assert_eq!(app.map_view.steps, -i8::try_from(spec.frame.zoom).unwrap());
    assert_eq!(wanted(&mut app, &mut pictures).frame.zoom, 0);
    app.apply(Action::FitMap);
    assert_eq!(app.map_view.steps, 0);
    assert_eq!(wanted(&mut app, &mut pictures).frame, spec.frame);
}

#[test]
fn control_and_the_wheel_zoom_at_the_pointer_and_the_plain_wheel_scrolls() {
    let (mut app, mut pictures, _, _) = shown();
    let pointer = on_map(&app);
    let under = app.map_view.drawn.unwrap().share_at(pointer);
    app.mouse(event(
        MouseEventKind::ScrollUp,
        pointer,
        KeyModifiers::CONTROL,
    ));
    // Ctrl and the wheel keep the focus, as the plain wheel does.
    assert_eq!((app.map_view.steps, app.pane), (1, Pane::Adventures));
    drawn_with(&mut app, &mut pictures, 100, 34);
    let after = app.map_view.drawn.unwrap().share_at(pointer);
    close(after.0, under.0);
    close(after.1, under.1);
    app.mouse(event(
        MouseEventKind::ScrollDown,
        pointer,
        KeyModifiers::CONTROL,
    ));
    assert_eq!(app.map_view.steps, 0);
    press(&mut app, MouseEventKind::ScrollDown, pointer);
    assert_eq!((app.map_view.steps, app.detail_scroll), (0, 1));
}

#[test]
fn a_drag_moves_only_the_crop_and_the_release_asks_for_a_new_picture() {
    let (mut app, mut pictures, spec, [x, y, width, height]) = shown();
    let at = on_map(&app);
    press(&mut app, MouseEventKind::Down(MouseButton::Left), at);
    assert_eq!(app.pane, Pane::Details);
    let to = Position::new(at.x + 2, at.y + 1);
    press(&mut app, MouseEventKind::Drag(MouseButton::Left), to);
    assert_eq!(app.map_view.pan, (2, 1));
    drawn_with(&mut app, &mut pictures, 100, 34);
    assert_eq!(app.map.wanted.as_ref(), Some(&spec));
    assert_eq!(crop_of(&mut pictures), [x - 16, y - 16, width, height]);
    // The release takes the new centre, and the old picture stays with its crop.
    press(&mut app, MouseEventKind::Up(MouseButton::Left), to);
    assert_eq!(app.map_view.pan, (0, 0));
    assert!(app.map_view.centre.is_some());
    drawn_with(&mut app, &mut pictures, 100, 34);
    let moved = app.map.wanted.clone().unwrap();
    assert!(moved != spec && moved.same_scene(&spec));
    close(moved.frame.left, spec.frame.left - 16.0 / spec.frame.scale);
    close(moved.frame.top, spec.frame.top - 16.0 / spec.frame.scale);
    // The crop of the old picture stays the same, so the terminal gets nothing new.
    assert!(pictures.placed_map().is_some());
    assert_eq!(placement(&mut pictures), "");
    assert_eq!(app.map.next_load(Instant::now()), Some(&moved));
}

#[test]
fn a_drag_to_the_margin_takes_the_new_centre_and_a_click_moves_nothing() {
    let (mut app, _, _, _) = shown();
    let margin = app.map_view.drawn.unwrap().margin;
    let at = on_map(&app);
    press(&mut app, MouseEventKind::Down(MouseButton::Left), at);
    let far = Position::new(at.x + margin.0, at.y);
    press(&mut app, MouseEventKind::Drag(MouseButton::Left), far);
    assert_eq!(app.map_view.pan, (0, 0));
    assert!(app.map_view.centre.is_some());
    assert_eq!(app.map_view.drag, Some(far));
    press(&mut app, MouseEventKind::Up(MouseButton::Left), far);
    assert_eq!(app.map_view.drag, None);
    // A click without a move keeps the map where it is.
    let (mut app, _, _, _) = shown();
    press(&mut app, MouseEventKind::Down(MouseButton::Left), at);
    press(&mut app, MouseEventKind::Up(MouseButton::Left), at);
    assert_eq!((app.map_view.centre, app.pane), (None, Pane::Details));
    // A press outside the map starts no drag.
    press(
        &mut app,
        MouseEventKind::Down(MouseButton::Left),
        Position::new(5, 9),
    );
    assert_eq!(app.map_view.drag, None);
}

#[test]
fn zero_and_another_adventure_bring_the_fit_back() {
    let (mut app, mut pictures, spec, _) = shown();
    app.pane = Pane::Details;
    app.apply(Action::ZoomIn);
    let at = on_map(&app);
    press(&mut app, MouseEventKind::Down(MouseButton::Left), at);
    press(
        &mut app,
        MouseEventKind::Drag(MouseButton::Left),
        Position::new(at.x + 1, at.y),
    );
    app.poi_focus = Some(focus(spec.adventure));
    app.apply(Action::FitMap);
    assert_eq!((app.map_view.steps, app.map_view.centre), (0, None));
    assert_eq!(app.map_view.pan, (0, 0));
    assert_eq!(app.poi_focus, None);
    assert_eq!(app.status.text, "map: the whole track");
    assert_eq!(wanted(&mut app, &mut pictures), spec);
    app.apply(Action::ZoomIn);
    app.select(0);
    app.follow_selection();
    assert_eq!(app.map_view, MapView::default());
}

#[test]
fn a_zoom_cuts_the_profile_to_the_box_and_zero_shows_the_whole_track() {
    let (mut app, mut pictures, _, _) = shown();
    let whole = profile::profile_rows(&drawn_with(&mut app, &mut pictures, 100, 34));
    assert!(whole[1].ends_with("300–940 m"), "{whole:#?}");
    assert!(whole.last().unwrap().ends_with(" 11.7 km"), "{whole:#?}");
    app.pane = Pane::Details;
    app.apply(Action::ZoomIn);
    let cut = profile::profile_rows(&drawn_with(&mut app, &mut pictures, 100, 34));
    // The legend keeps the numbers of the whole track and adds the range of the box.
    assert_eq!(cut[0], whole[0]);
    assert_eq!(cut[1], format!("{}   km 3.9–9.1", whole[1]));
    // The axes show the real km and the heights of the range.
    assert!(cut[2].starts_with("750 m ┤"), "{cut:#?}");
    assert!(cut.last().unwrap().starts_with("       3.9 "), "{cut:#?}");
    assert!(cut.last().unwrap().ends_with(" 9.1 km"), "{cut:#?}");
    app.apply(Action::FitMap);
    let fit = profile::profile_rows(&drawn_with(&mut app, &mut pictures, 100, 34));
    assert_eq!(fit, whole);
}

#[test]
fn the_profile_keeps_the_cut_while_the_map_is_out_of_view() {
    let (mut app, mut pictures, _, _) = shown();
    app.pane = Pane::Details;
    app.apply(Action::ZoomIn);
    drawn_with(&mut app, &mut pictures, 100, 34);
    // The scroll moves the box of the map with its borders out of the column.
    app.detail_scroll = usize::from(app.map_view.drawn.unwrap().cells.1) + 2;
    let rows = profile::profile_rows(&drawn_with(&mut app, &mut pictures, 100, 34));
    assert_eq!(app.map_view.drawn, None);
    assert!(rows[1].ends_with("   km 3.9–9.1"), "{rows:#?}");
    assert!(rows.last().unwrap().ends_with(" 9.1 km"), "{rows:#?}");
}

#[test]
fn the_marker_of_the_profile_goes_into_the_picture_and_the_old_picture_stands_in() {
    let (mut app, mut pictures, before, _) = shown();
    app.apply(Action::Enter);
    app.focus(DetailBox::Elevation);
    app.apply(Action::EnterBox);
    for _ in 0..5 {
        app.apply(Action::Right);
    }
    let terminal = drawn_with(&mut app, &mut pictures, 100, 34);
    let wanted = app.map.wanted.clone().unwrap();
    assert_eq!(wanted.marker, app.marker_point());
    assert!(wanted.marker.is_some());
    // The picture of the old spec shows until the picture with the marker comes.
    assert!(before.same_scene(&wanted));
    // The tile map draws no text dot: the render draws the marker with its ring.
    let visible = app.map_view.drawn.unwrap().visible;
    assert!(
        visible
            .positions()
            .all(|at| terminal.backend().buffer()[at].symbol() != "●"),
        "{}",
        screen(&terminal)
    );
}

#[test]
fn a_click_on_a_poi_of_the_tile_map_opens_it_and_esc_closes_the_popup() {
    use crate::model::{Poi, PoiCategory};
    let (mut app, mut pictures, _, _) = shown();
    let index = app.order[app.cursor];
    let id = app.adventures[index].id;
    let at = app.shapes[&id].tracked.as_ref().unwrap().lines[0][3];
    let tracked = app.adventures[index]
        .tracks
        .iter_mut()
        .find(|track| track.kind == TrackKind::Tracked)
        .unwrap();
    tracked.pois = vec![Poi {
        osm_id: "node/7".to_owned(),
        category: PoiCategory::Bakery,
        name: Some("Invented Bakery".to_owned()),
        at,
        at_m: 500,
        off_m: 20,
        opening_hours: None,
        tags: std::collections::BTreeMap::new(),
    }];
    drawn_with(&mut app, &mut pictures, 100, 34);
    let on_poi = |app: &App| {
        let visible = app.map_view.drawn.unwrap().visible;
        visible
            .positions()
            .find(|&cell| app.poi_at(cell).is_some())
            .unwrap()
    };
    let cell = on_poi(&app);
    press(&mut app, MouseEventKind::Down(MouseButton::Left), cell);
    press(&mut app, MouseEventKind::Up(MouseButton::Left), cell);
    assert_eq!(app.inside_box(), Some(DetailBox::Map));
    assert_eq!(app.focus_of(id).unwrap().osm_id, "node/7");
    assert_eq!(app.cursor_poi().unwrap().osm_id, "node/7");
    // A click on the map beside the POIs closes the popup, and the map keeps the keys.
    drawn_with(&mut app, &mut pictures, 100, 34);
    let beside = app
        .map_view
        .drawn
        .unwrap()
        .visible
        .positions()
        .find(|&cell| app.poi_at(cell).is_none())
        .unwrap();
    press(&mut app, MouseEventKind::Down(MouseButton::Left), beside);
    press(&mut app, MouseEventKind::Up(MouseButton::Left), beside);
    assert_eq!(app.poi_focus, None);
    assert_eq!(app.inside_box(), Some(DetailBox::Map));
    // Esc closes the popup too.
    let cell = on_poi(&app);
    press(&mut app, MouseEventKind::Down(MouseButton::Left), cell);
    press(&mut app, MouseEventKind::Up(MouseButton::Left), cell);
    assert!(app.poi_focus.is_some());
    app.apply(Action::Back);
    assert_eq!(app.poi_focus, None);
    assert_eq!(app.inside_box(), Some(DetailBox::Map));
    // A drag that starts on the POI pans the map and opens nothing.
    app.apply(Action::Back);
    drawn_with(&mut app, &mut pictures, 100, 34);
    let cell = on_poi(&app);
    press(&mut app, MouseEventKind::Down(MouseButton::Left), cell);
    let moved = Position::new(cell.x + 2, cell.y);
    press(&mut app, MouseEventKind::Drag(MouseButton::Left), moved);
    press(&mut app, MouseEventKind::Up(MouseButton::Left), moved);
    assert_eq!(app.poi_focus, None);
}

#[test]
fn the_tile_map_labels_each_poi_row_with_its_number() {
    use crate::model::{Poi, PoiCategory};
    let (mut app, mut pictures, _, _) = shown();
    let index = app.order[app.cursor];
    let id = app.adventures[index].id;
    let line = app.shapes[&id].tracked.as_ref().unwrap().lines[0].clone();
    let tracked = app.adventures[index]
        .tracks
        .iter_mut()
        .find(|track| track.kind == TrackKind::Tracked)
        .unwrap();
    let poi = |osm_id: &str, category, at, at_m| Poi {
        osm_id: osm_id.to_owned(),
        category,
        name: None,
        at,
        at_m,
        off_m: 20,
        opening_hours: None,
        tags: std::collections::BTreeMap::new(),
    };
    tracked.pois = vec![
        poi("node/1", PoiCategory::Spring, line[1], 100),
        poi("node/2", PoiCategory::Bakery, line[6], 4_000),
    ];
    let terminal = drawn_with(&mut app, &mut pictures, 100, 34);
    let labels: Vec<String> = terminal
        .backend()
        .buffer()
        .content()
        .iter()
        .filter(|cell| cell.style().bg == Some(Color::White))
        .map(|cell| cell.symbol().to_owned())
        .collect();
    assert!(labels.contains(&"1".to_owned()), "{labels:?}");
    assert!(labels.contains(&"2".to_owned()), "{labels:?}");
}
