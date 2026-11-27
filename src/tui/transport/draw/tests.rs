//! The screen of the Transport tab on a test backend: the list, the boxes, the bar with the
//! attribution, the message row, the picker and the help.

use crossterm::event::{KeyCode, KeyEvent};
use jiff::{Timestamp, tz::TimeZone};
use ratatui::{Terminal, backend::TestBackend};

use super::*;
use crate::{
    model::{AdventureId, Direction, Trip},
    transit::{Found, SOURCES, Search},
    tui::{
        tabs::Tab,
        transport::{
            app::{
                Command,
                tests::{app, bare_app, home, itinerary, store_trip},
            },
            keys::Action,
        },
    },
};

/// The screen of `app` at 140 columns, so the right groups of the bar show.
fn screen(app: &mut App, height: u16) -> String {
    let mut terminal = Terminal::new(TestBackend::new(140, height)).unwrap();
    let clock = Clock {
        now: Timestamp::UNIX_EPOCH,
        zone: TimeZone::UTC,
    };
    let mut bar = TabBar::new(Tab::Transport);
    terminal
        .draw(|frame| draw(frame, app, &clock, &mut bar))
        .unwrap();
    frame::buffer::joined(terminal.backend().buffer())
}

/// The app on Ridge Trail with home and a stored outbound trip, and no return trip.
fn ridge() -> App {
    let mut app = app();
    app.places = vec![home()];
    let mut trip_itinerary = itinerary("2026-05-18T06:12:00Z", "2026-05-18T08:00:00Z");
    let mut walk = trip_itinerary.legs[0].clone();
    walk.mode = "WALK".to_owned();
    walk.line = None;
    walk.from.name = "Fernhill".to_owned();
    walk.to.name = "END".to_owned();
    walk.from.platform = Some("2".to_owned());
    trip_itinerary.legs[0].from.platform = Some("12".to_owned());
    trip_itinerary.legs.push(walk);
    store_trip(
        &mut app,
        Trip {
            adventure: AdventureId(1),
            direction: Direction::Outbound,
            origin: "Ashford".to_owned(),
            destination: "Example Village".to_owned(),
            itinerary: trip_itinerary,
            fetched_at: "2026-05-01T10:00:00Z".parse().unwrap(),
        },
    );
    let trips = app
        .trips
        .iter()
        .filter(|trip| (trip.adventure, trip.direction) != (AdventureId(1), Direction::Return))
        .cloned()
        .collect();
    app.set_trips(trips);
    app.select_adventure(AdventureId(1));
    app
}

#[test]
fn the_list_shows_the_groups_and_the_outbound_departure() {
    let mut app = ridge();
    let text = screen(&mut app, 30);
    assert!(text.contains("Planned"), "{text}");
    assert!(text.contains("Valley Walk"), "{text}");
    assert!(text.contains("no trip"), "{text}");
    assert!(text.contains("Mon 18 May 06:12 · Ashford"), "{text}");
    assert_eq!(app.layout.entries.len(), 4);
    assert_eq!(app.layout.boxes.len(), 2);
}

#[test]
fn the_boxes_show_the_summary_and_one_row_per_leg() {
    let mut app = ridge();
    let text = screen(&mut app, 30);
    assert!(text.contains("Ridge Trail"), "{text}");
    assert!(text.contains("18 May – 20 May 2026"), "{text}");
    assert!(text.contains("home: Ashford"), "{text}");
    assert!(
        text.contains("Outbound · Mon 18 May · Ashford → Example Village"),
        "{text}"
    );
    assert!(
        text.contains("Mon 18 May 06:12 → 08:00 · 1:48 h · direct"),
        "{text}"
    );
    assert!(
        text.contains("06:12  RE 9          Ashford Hbf → Fernhill"),
        "{text}"
    );
    assert!(text.contains("pl. 12"), "{text}");
    assert!(
        text.contains("walk 108 min  Fernhill → Example Village"),
        "{text}"
    );
    assert!(!text.contains("pl. 2"), "{text}");
    assert!(text.contains("Return · Wed 20 May"), "{text}");
    assert!(text.contains("No trip. f searches it."), "{text}");
}

#[test]
fn the_bar_shows_the_tabs_the_name_and_the_attribution() {
    let mut app = ridge();
    let text = screen(&mut app, 30);
    assert!(text.contains(&crate::tui::tabs::group_text()), "{text}");
    assert!(text.contains(SOURCES), "{text}");
    assert!(
        text.contains("f search · x remove · a add · tab box"),
        "{text}"
    );
    app.apply(Action::Right);
    let text = screen(&mut app, 30);
    assert!(text.contains("h list"), "{text}");
}

#[test]
fn a_running_search_shows_in_the_bar_and_an_error_in_the_message_row() {
    let mut app = ridge();
    let Some(Command::Search(search)) = ({
        app.apply(Action::Search);
        app.dialog_key(&KeyEvent::from(KeyCode::Enter))
    }) else {
        panic!("no search");
    };
    app.searching = Some(*search);
    let text = screen(&mut app, 30);
    assert!(text.contains("searching…"), "{text}");
    app.status.error = Some("the search failed: no network".to_owned());
    let text = screen(&mut app, 30);
    assert!(text.contains("the search failed: no network"), "{text}");
    app.status.error = None;
    app.status.text = "stored the outbound trip".to_owned();
    let text = screen(&mut app, 30);
    assert!(text.contains("stored the outbound trip"), "{text}");
}

#[test]
fn the_prompt_the_question_the_picker_and_the_help_draw() {
    let mut app = ridge();
    app.apply(Action::Search);
    let text = screen(&mut app, 30);
    assert!(
        text.contains("outbound, d 7:00 or a 10:00: d 6:12"),
        "{text}"
    );
    app.overlay = None;
    app.apply(Action::Remove);
    let text = screen(&mut app, 30);
    assert!(
        text.contains("Remove the outbound trip of \"Ridge Trail\"?"),
        "{text}"
    );
    app.overlay = None;
    let search = Search {
        adventure: AdventureId(1),
        direction: Direction::Outbound,
        origin: "Ashford".to_owned(),
        destination: "Example Village".to_owned(),
        query: crate::transit::Query {
            from: crate::model::Coordinate {
                latitude: 51.0,
                longitude: 12.0,
            },
            to: crate::model::Coordinate {
                latitude: 50.0,
                longitude: 10.0,
            },
            time: "2026-05-18T07:00:00Z".parse().unwrap(),
            arrive_by: false,
        },
    };
    let found = Found {
        itinerary: itinerary("2026-05-18T07:12:00Z", "2026-05-18T09:00:00Z"),
        json: "{}".to_owned(),
    };
    app.found(search, Ok(vec![found]));
    let text = screen(&mut app, 30);
    assert!(
        text.contains("Trips of Transitous · outbound · Ridge Trail"),
        "{text}"
    );
    assert!(text.contains("07:12–09:00  RE 9"), "{text}");
    assert!(text.contains("1:48 h · direct"), "{text}");
    app.overlay = None;
    app.apply(Action::Help);
    let text = screen(&mut app, 30);
    assert!(text.contains("Transport keys"), "{text}");
}

#[test]
fn the_minimal_layout_and_an_empty_list() {
    let mut app = ridge();
    app.apply(Action::ToggleLayout);
    let text = screen(&mut app, 30);
    assert!(!text.contains("Adventures"), "{text}");
    assert!(text.contains("Valley Walk"), "{text}");
    let mut empty = App::new(Vec::new(), frame::Layout::Maximal, TimeZone::UTC);
    let text = screen(&mut empty, 20);
    assert!(text.contains("No adventures yet."), "{text}");
    assert!(
        text.contains("a add · H L tabs · ? help · q quit"),
        "{text}"
    );
    assert!(empty.layout.boxes.is_empty());
}

#[test]
fn a_list_without_transport_says_how_to_add_it_and_a_shows_its_picker() {
    let mut app = bare_app();
    let text = screen(&mut app, 30);
    assert!(text.contains("No transport yet."), "{text}");
    assert!(text.contains("Press a to pick an"), "{text}");
    assert!(text.contains("Routes tab."), "{text}");
    assert!(!text.contains("Valley Walk"), "{text}");
    assert!(app.layout.boxes.is_empty());
    app.apply(Action::Add);
    let text = screen(&mut app, 30);
    assert!(text.contains("Adventures without transport"), "{text}");
    assert!(text.contains("Valley Walk"), "{text}");
    assert!(text.contains("14 Jun 2026"), "{text}");
    assert!(text.contains("Heath Day"), "{text}");
    assert!(text.contains("enter take · esc cancel"), "{text}");
}

#[test]
fn without_home_the_header_asks_for_a_star_and_a_trip_without_legs_says_so() {
    let mut app = ridge();
    app.places.clear();
    app.trips
        .iter_mut()
        .find(|trip| (trip.adventure, trip.direction) == (AdventureId(1), Direction::Outbound))
        .unwrap()
        .itinerary
        .legs
        .clear();
    let text = screen(&mut app, 30);
    assert!(text.contains("home: star a place in Weather"), "{text}");
    assert!(
        text.contains("The legs of this trip did not load."),
        "{text}"
    );
}

#[test]
fn a_short_screen_scrolls_the_list_to_the_selected_entry() {
    let mut app = ridge();
    app.select_adventure(AdventureId(4));
    let text = screen(&mut app, 8);
    assert!(text.contains("Heath Day"), "{text}");
    assert!(app.scroll > 0);
}
