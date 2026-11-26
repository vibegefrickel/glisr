//! The tests of the state of the Routes tab, and the invented adventures that the draw tests and
//! the session tests share.

mod lists;
mod navigation;

use jiff::civil::{Date, date};

use super::*;
use crate::model::{Coordinate, Link, LinkId, Stats, Status, Track};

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

/// The app with the invented adventures and the shapes of the first done trip.
pub(crate) fn app() -> App {
    let mut app = App::new(adventures(), Layout::Maximal);
    app.shapes.insert(
        AdventureId(1),
        Shapes {
            planned: Some(shape(10, 50.0)),
            tracked: Some(shape(9, 60.0)),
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
