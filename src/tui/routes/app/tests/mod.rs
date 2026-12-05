//! The tests of the state of the Routes tab, and the invented adventures that the draw tests and
//! the session tests share.

mod areas;
mod boxes;
mod edits;
mod import;
mod links;
mod lists;
mod map;
mod merge;
mod navigation;
mod pois;
mod split;

use crossterm::event::KeyCode;
use jiff::civil::date;

use super::*;
use crate::{
    model::{Coordinate, Link, LinkId, NoteKind, Stats, Status, Track},
    tracks::shape::Shape,
};

/// A track that runs north-east from 50.0°, 10.0° over `steps` points of 0.01°.
pub(crate) fn shape(steps: usize, lift: f64) -> Shape {
    let lines = vec![
        (0..steps)
            .map(|step| Coordinate {
                latitude: 50.0 + step as f64 / 100.0,
                longitude: 10.0 + step as f64 / 100.0,
            })
            .collect(),
    ];
    let series = (0..steps)
        .map(|step| (step as f64 * 1300.0, 300.0 + lift * step as f64))
        .collect();
    Shape { lines, series }
}

fn track(kind: TrackKind, distance_m: u32) -> Track {
    let corner = |offset: f64| Coordinate {
        latitude: 50.0 + offset,
        longitude: 10.0 + offset,
    };
    Track {
        kind,
        file_names: vec![format!("{}.gpx", kind.key())],
        areas: Vec::new(),
        area_marks: Vec::new(),
        pois: Vec::new(),
        stats: Stats {
            distance_m,
            ascent_m: 640,
            descent_m: 610,
            lowest_m: Some(300),
            highest_m: Some(940),
            total_s: (kind == TrackKind::Tracked).then_some(5 * 3600),
            moving_s: (kind == TrackKind::Tracked).then_some(4 * 3600),
            start: corner(0.0),
            end: corner(0.09),
            south_west: corner(0.0),
            north_east: corner(0.09),
        },
    }
}

fn adventure(
    id: i64,
    name: &str,
    status: Status,
    dates: (Option<Date>, Option<Date>),
) -> Adventure {
    Adventure {
        id: AdventureId(id),
        name: name.to_owned(),
        status,
        start_date: dates.0,
        end_date: dates.1,
        region: Some("Example Village".to_owned()),
        notes: String::new(),
        post_notes: String::new(),
        links: Vec::new(),
        outdooractive_url: None,
        map_layer: MapLayer::default(),
        activity: crate::model::Activity::default(),
        group: false,
        list_id: None,
        tracks: Vec::new(),
    }
}

/// Four invented adventures in the order of their ids: a done trip with both tracks, a planned
/// trip without a date, a planned trip with a date and a planned track, and an older done trip.
pub(crate) fn adventures() -> Vec<Adventure> {
    let mut ridge = adventure(
        1,
        "Ridge Trail",
        Status::Done,
        (Some(date(2026, 5, 18)), Some(date(2026, 5, 20))),
    );
    ridge.tracks = vec![
        track(TrackKind::Planned, 60_000),
        track(TrackKind::Tracked, 62_149),
    ];
    ridge.notes = "Water at the hut. The second spring is dry in summer.".to_owned();
    ridge.links = vec![Link {
        id: LinkId(1),
        label: "Tour".to_owned(),
        url: "https://example.org/tour".to_owned(),
        position: 0,
    }];
    let mut lake = adventure(2, "Lake Loop", Status::Planned, (None, None));
    lake.region = None;
    let mut valley = adventure(
        3,
        "Valley Walk",
        Status::Planned,
        (Some(date(2026, 6, 14)), None),
    );
    valley.tracks = vec![track(TrackKind::Planned, 24_500)];
    let heath = adventure(
        4,
        "Heath Day",
        Status::Done,
        (Some(date(2025, 9, 6)), Some(date(2025, 9, 6))),
    );
    vec![ridge, lake, valley, heath]
}

/// Puts the focus inside the box `target` of the details.
pub(crate) fn inside(app: &mut App, target: DetailBox) {
    app.pane = Pane::Details;
    app.detail_box = target;
    app.in_box = true;
}

/// `i` on the Packing list box: the picker of the packing list of the selected adventure.
pub(crate) fn pick_list(app: &mut App) -> Option<Command> {
    app.pane = Pane::Details;
    app.focus(DetailBox::PackingList);
    app.apply(Action::EnterBox)
}

/// The app with the invented adventures and the shapes of the first done trip.
pub(crate) fn app() -> App {
    let mut app = App::new(adventures(), Layout::Maximal);
    app.shapes.insert(
        AdventureId(1),
        Shapes {
            planned: Some(shape(10, 50.0)),
            tracked: Some(shape(9, 60.0)),
            ..Shapes::default()
        },
    );
    app
}

#[test]
fn the_view_cycles_and_picks_the_top_track() {
    let mut app = app();
    let ridge = app.adventures[0].clone();
    let valley = app.adventures[2].clone();
    assert_eq!(app.top_track(&ridge), Some(TrackKind::Tracked));
    assert_eq!(app.top_track(&valley), Some(TrackKind::Planned));
    app.apply(Action::NextView);
    assert_eq!(app.view, View::Planned);
    assert_eq!(app.top_track(&ridge), Some(TrackKind::Planned));
    app.apply(Action::NextView);
    assert_eq!(app.view, View::Tracked);
    assert_eq!(app.top_track(&valley), None);
    app.apply(Action::NextView);
    assert_eq!(app.view, View::Both);
}

#[test]
fn another_selected_adventure_starts_with_the_view_both() {
    let mut app = app();
    app.follow_selection();
    app.apply(Action::NextView);
    app.follow_selection();
    assert_eq!(app.view, View::Planned);
    app.select(1);
    app.follow_selection();
    assert_eq!(app.view, View::Both);
    app.apply(Action::NextView);
    app.select(0);
    app.select(1);
    app.follow_selection();
    assert_eq!(app.view, View::Planned, "the same adventure keeps its view");
}

#[test]
fn the_help_the_layout_and_the_list_keys() {
    let mut app = app();
    app.apply(Action::Help);
    assert_eq!(app.mode(), Mode::Help);
    assert!(app.waits_for_a_key());
    app.overlay = None;
    app.apply(Action::ToggleLayout);
    assert_eq!(app.panes.layout(), Layout::Minimal);
    app.apply(Action::ToggleList);
    assert!(!app.panes.list_shown());
    assert_eq!(app.pane, Pane::Details);
    // The list shows again, and the focus stays in the details.
    app.apply(Action::ToggleList);
    assert!(app.panes.list_shown());
    assert_eq!(app.pane, Pane::Details);
    app.apply(Action::ToggleList);
    app.apply(Action::Filter);
    assert!(app.panes.list_shown());
    assert_eq!((app.mode(), app.pane), (Mode::Filter, Pane::Adventures));
    assert_eq!(app.apply(Action::Quit), Some(Command::Quit));
}

#[test]
fn the_filter_narrows_the_list_and_esc_clears_it() {
    let mut app = app();
    app.apply(Action::Filter);
    for character in "village".chars() {
        app.filter_key(KeyEvent::from(KeyCode::Char(character)));
    }
    // Lake Loop has no region, so the filter on the region hides it.
    assert_eq!(app.order.len(), 3);
    app.filter_key(KeyEvent::from(KeyCode::Enter));
    assert_eq!(app.mode(), Mode::Normal);
    assert_eq!(app.status.text, "filter: village · Esc clears");
    app.set_filter("ridge");
    assert_eq!(
        app.selected().map(|adventure| adventure.id),
        Some(AdventureId(1))
    );
    app.set_filter("nothing");
    assert_eq!(app.selected(), None);
    app.apply(Action::Filter);
    app.filter_key(KeyEvent::from(KeyCode::Esc));
    assert_eq!(app.order.len(), 4);
    assert!(app.filter.is_empty());
}

#[test]
fn a_filter_key_that_changes_no_text_keeps_the_cursor() {
    let mut app = app();
    app.apply(Action::Down);
    app.apply(Action::Filter);
    app.filter_key(KeyEvent::from(KeyCode::Left));
    assert_eq!(app.cursor, 1);
    assert_eq!(app.mode(), Mode::Filter);
}

#[test]
fn the_status_clears_and_the_mode_names_show() {
    let mut status = super::Status {
        text: "a".to_owned(),
        error: Some("b".to_owned()),
    };
    status.clear();
    assert!(status.text.is_empty() && status.error.is_none());
    assert_eq!(
        [Mode::Normal, Mode::Filter, Mode::Help].map(Mode::name),
        ["NORMAL", "FILTER", "HELP"]
    );
}

#[test]
fn esc_in_the_list_clears_a_kept_filter() {
    let mut app = app();
    app.set_filter("ridge");
    assert_eq!(app.order.len(), 1);
    app.apply(Action::Back);
    assert!(app.filter.is_empty());
    assert_eq!(app.order.len(), 4);
    app.apply(Action::Back);
    assert_eq!(app.pane, Pane::Adventures);
}

#[test]
fn the_cache_keeps_the_shapes_of_the_last_eight_adventures() {
    let mut app = app();
    app.loading.insert(AdventureId(1));
    for id in 1..=9 {
        app.store_shapes(AdventureId(id), Shapes::default());
    }
    assert_eq!(app.shapes.len(), SHAPE_CACHE);
    assert!(!app.shapes.contains_key(&AdventureId(1)));
    assert!(app.shapes.contains_key(&AdventureId(2)));
    assert!(app.loading.is_empty());
    // A new result for a known adventure makes it the newest.
    app.store_shapes(AdventureId(2), Shapes::default());
    app.store_shapes(AdventureId(10), Shapes::default());
    assert!(app.shapes.contains_key(&AdventureId(2)));
    assert!(!app.shapes.contains_key(&AdventureId(3)));
}

#[test]
fn a_selection_refreshes_the_shapes_in_the_cache() {
    let mut app = app();
    for id in 1..=8 {
        app.store_shapes(AdventureId(id), Shapes::default());
    }
    app.touch_shapes(AdventureId(1));
    app.touch_shapes(AdventureId(99));
    app.store_shapes(AdventureId(20), Shapes::default());
    assert!(app.shapes.contains_key(&AdventureId(1)));
    assert!(!app.shapes.contains_key(&AdventureId(2)));
}

#[test]
fn a_new_result_of_a_track_replaces_its_error() {
    let mut shapes = Shapes::default();
    shapes.set(TrackKind::Tracked, Err("broken".to_owned()));
    assert_eq!(shapes.error(TrackKind::Tracked), Some("broken"));
    assert_eq!(shapes.error(TrackKind::Planned), None);
    shapes.set(TrackKind::Tracked, Ok(Some(shape(3, 50.0))));
    assert_eq!(shapes.error(TrackKind::Tracked), None);
    assert!(shapes.get(TrackKind::Tracked).is_some());
}
