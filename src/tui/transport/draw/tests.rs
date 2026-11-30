//! The screen of the Transport tab on a test backend: the search at the top, the transports under
//! it, the results and the legs on the right, the bar with the attribution, the message row, the
//! pickers and the help.

use crossterm::event::{KeyCode, KeyEvent};
use jiff::{Timestamp, tz::TimeZone};
use ratatui::{Terminal, backend::TestBackend};

use super::*;
use crate::{
    geo::search::Hit,
    model::{Coordinate, TripId},
    transit::SOURCES,
    tui::transport::{
        app::{
            Field, KnownPlace, Results,
            tests::{app, bare_app, found, list_search, trip},
        },
        keys::Action,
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

#[test]
fn the_search_stays_at_the_top_and_the_transports_show_two_rows_each() {
    let mut app = app();
    let text = screen(&mut app, 30);
    assert!(text.contains("from Ashford"), "{text}");
    assert!(
        text.contains("to a place, as Bern tomorrow around 11"),
        "{text}"
    );
    assert!(text.contains("   departs now"), "{text}");
    assert!(text.contains("Ashford → Stop 1"), "{text}");
    assert!(
        text.contains("Mon 18 May 06:12 · 1:48 h…   Ridge Trail"),
        "{text}"
    );
    assert!(text.contains("Mon 1 Jun 08:00 · 1:48 h · direct"), "{text}");
    assert!(
        text.contains("Sat 6 Sep 16:00 · 1:48 h · d…  Heath Day"),
        "{text}"
    );
    assert_eq!(app.layout.entries.len(), 5);
    assert_eq!(app.layout.search.height, 3);
    assert!(text.contains("Transports"), "{text}");
}

#[test]
fn only_the_transports_scroll_and_the_search_stays() {
    let mut app = app();
    app.apply(Action::Last);
    let text = screen(&mut app, 12);
    assert!(text.contains("from Ashford"), "{text}");
    assert!(text.contains("Stop 5"), "{text}");
    assert!(!text.contains("Stop 1 "), "{text}");
    assert_eq!(app.scroll % 2, 0);
    assert!(app.layout.entries.iter().all(|(cursor, _)| *cursor > 2));
}

#[test]
fn the_right_pane_shows_the_legs_and_the_adventure_of_the_selected_transport() {
    let mut app = app();
    app.select_trip(TripId(2));
    let text = screen(&mut app, 30);
    assert!(
        text.contains("the return trip of \"Ridge Trail\" · A drops the link"),
        "{text}"
    );
    assert!(
        text.contains("Wed 20 May 15:00 → 16:48 · 1:48 h · direct"),
        "{text}"
    );
    assert!(
        text.contains("15:00  RE 9  Ashford Hbf → Fernhill"),
        "{text}"
    );
    assert!(text.contains("x remove · A unlink · g r routes"), "{text}");
    app.select_trip(TripId(3));
    let text = screen(&mut app, 30);
    assert!(text.contains("no adventure · A links one"), "{text}");
    assert!(text.contains("x remove · A link"), "{text}");
}

#[test]
fn a_transport_without_legs_says_so() {
    let mut app = bare_app();
    let mut broken = trip(1, "2026-05-18T06:12:00Z", None);
    broken.itinerary.legs.clear();
    app.set_trips(vec![broken]);
    app.select_trip(TripId(1));
    let text = screen(&mut app, 30);
    assert!(
        text.contains("The legs of this trip did not load."),
        "{text}"
    );
}

#[test]
fn the_results_show_one_row_each_and_the_legs_of_the_result_under_the_cursor() {
    let mut app = app();
    let mut walk = found("2026-05-18T07:12:00Z", "2026-05-18T09:00:00Z");
    let mut leg = walk.itinerary.legs[0].clone();
    leg.mode = "WALK".to_owned();
    leg.line = None;
    leg.from.name = "Fernhill".to_owned();
    leg.to.name = "END".to_owned();
    walk.itinerary.legs[0].from.platform = Some("12".to_owned());
    walk.itinerary.legs.push(leg);
    app.found(
        crate::transit::Search {
            attachment: Some(crate::tui::transport::app::tests::link(
                1,
                crate::model::Direction::Outbound,
            )),
            ..list_search()
        },
        Ok(vec![
            found("2026-05-18T06:12:00Z", "2026-05-18T08:00:00Z"),
            walk,
        ]),
    );
    app.apply(Action::Down);
    let text = screen(&mut app, 30);
    assert!(text.contains("Ashford → Example Village"), "{text}");
    assert!(
        text.contains(
            "Mon 18 May · 2 results · the outbound trip of \"Ridge Trail\" · a saves one"
        ),
        "{text}"
    );
    assert!(text.contains("06:12–08:00  RE 9"), "{text}");
    assert!(text.contains("07:12–09:00  RE 9"), "{text}");
    assert!(text.contains("1:48 h · direct"), "{text}");
    assert!(text.contains("Legs of the result"), "{text}");
    assert!(text.contains("pl. 12"), "{text}");
    assert!(text.contains("walk 108 min"), "{text}");
    assert!(text.contains("Fernhill → Example Village"), "{text}");
    assert!(text.contains("j k result · a enter save"), "{text}");
    assert_eq!(app.layout.results.len(), 2);
}

#[test]
fn the_selected_search_paints_the_ground_of_each_row_and_no_dim_text() {
    let mut terminal = Terminal::new(TestBackend::new(140, 30)).unwrap();
    let clock = Clock {
        now: Timestamp::UNIX_EPOCH,
        zone: TimeZone::UTC,
    };
    let mut bar = TabBar::new(Tab::Transport);
    for (pane, ground) in [
        (Pane::List, frame::selection()),
        (Pane::Detail, frame::unfocused_selection()),
    ] {
        let mut app = app();
        app.cursor = 0;
        app.pane = pane;
        terminal
            .draw(|frame| draw(frame, &mut app, &clock, &mut bar))
            .unwrap();
        let search = app.layout.search;
        let buffer = terminal.backend().buffer();
        for y in search.y..search.bottom() {
            for x in search.x..search.right() {
                let cell = &buffer[(x, y)];
                assert_eq!(cell.bg, ground.bg.unwrap(), "{pane:?} {x} {y}");
                assert_ne!(cell.fg, frame::dim().fg.unwrap(), "{pane:?} {x} {y}");
            }
        }
    }
}

#[test]
fn the_search_shows_its_cursor_and_the_completion_while_it_takes_the_keys() {
    let mut app = app();
    app.apply(Action::EditSearch);
    app.search_key(&KeyEvent::from(KeyCode::Char('A')));
    let text = screen(&mut app, 30);
    assert!(text.contains("to Ashford"), "{text}");
    assert!(text.contains("→ completion · ↑ ↓ day"), "{text}");
}

#[test]
fn the_search_shows_the_start_the_line_and_the_read_moment_under_it() {
    let mut app = app();
    app.apply(Action::EditSearch);
    app.form.line = "Bern tomorrow around 11".into();
    let text = screen(&mut app, 30);
    // The rows join without a break, so the order of the texts is the order of the rows.
    let position = |needle: &str| text.find(needle).unwrap_or_else(|| panic!("{text}"));
    let start = position("from Ashford");
    let line = position("to Bern tomorrow around 11");
    let reading = position("   Mon 11 May, departs from 10:30");
    assert!(start < line && line < reading, "{text}");
    app.form.start = Some(KnownPlace {
        text: "Example Village".to_owned(),
        point: Coordinate {
            latitude: 50.0,
            longitude: 10.0,
        },
    });
    app.form.line = "Bern 31.2.".into();
    let text = screen(&mut app, 30);
    assert!(text.contains("from Example Village"), "{text}");
    assert!(text.contains("is not a valid date"), "{text}");
    assert!(text.contains("backspace on an empty line: home"), "{text}");
    app.form.start = None;
    app.places.retain(|place| !place.starred);
    let text = screen(&mut app, 30);
    assert!(
        text.contains("from star a place in the Weather tab"),
        "{text}"
    );
}

#[test]
fn a_running_search_shows_in_the_bar_and_a_note_shows_on_the_right() {
    let mut app = app();
    let text = screen(&mut app, 30);
    assert!(text.contains("s gives the search the keys"), "{text}");
    assert!(text.contains("s enter search · j k transports"), "{text}");
    app.searching = Some(list_search());
    let text = screen(&mut app, 30);
    assert!(text.contains("searching…"), "{text}");
    assert!(text.contains("Transitous searches the trips…"), "{text}");
    app.status.error = Some("the search failed: no network".to_owned());
    let text = screen(&mut app, 30);
    assert!(text.contains("the search failed: no network"), "{text}");
    app.status.error = None;
    app.status.text = "saved the transport".to_owned();
    let text = screen(&mut app, 30);
    assert!(text.contains("saved the transport"), "{text}");
}

#[test]
fn the_bar_shows_the_tabs_the_adventure_and_the_attribution() {
    let mut app = app();
    app.select_trip(TripId(1));
    let text = screen(&mut app, 30);
    assert!(text.contains(&crate::tui::tabs::group_text()), "{text}");
    assert!(text.contains(SOURCES), "{text}");
    assert!(text.contains("Ridge Trail"), "{text}");
}

#[test]
fn the_question_the_pickers_and_the_help_draw() {
    let mut app = app();
    app.select_trip(TripId(3));
    app.apply(Action::Remove);
    let text = screen(&mut app, 30);
    assert!(
        text.contains("Remove the transport Ashford → Stop 3 on Mon 1 Jun 08:00?"),
        "{text}"
    );
    app.overlay = None;
    app.apply(Action::Attach);
    let text = screen(&mut app, 30);
    assert!(text.contains(ADVENTURE_PICKER_TITLE), "{text}");
    assert!(text.contains("14 Jun 2026"), "{text}");
    app.overlay = None;
    app.ready = Some(crate::tui::transport::app::PlacePicker {
        field: Field::To,
        stops: false,
        hits: vec![Hit {
            name: "Fernhill".to_owned(),
            region: None,
            country: Some("Germany".to_owned()),
            country_code: None,
            latitude: 50.2,
            longitude: 11.0,
            timezone: None,
        }],
        filter: tuilibr::text_field::TextField::default(),
        cursor: 0,
    });
    app.open_ready();
    let text = screen(&mut app, 30);
    assert!(text.contains(PLACE_PICKER_TITLE), "{text}");
    assert!(text.contains("Fernhill, Germany"), "{text}");
    app.overlay = None;
    app.apply(Action::Help);
    let text = screen(&mut app, 30);
    assert!(text.contains("Transport keys"), "{text}");
    app.overlay = Some(Overlay::Commands);
    let text = screen(&mut app, 30);
    assert!(text.contains("delete"), "{text}");
}

#[test]
fn the_minimal_layout_a_hidden_list_and_an_empty_list() {
    let mut app = app();
    app.apply(Action::ToggleLayout);
    let text = screen(&mut app, 30);
    assert!(!text.contains("Transports"), "{text}");
    assert!(text.contains("Stop 1"), "{text}");
    app.apply(Action::ToggleList);
    let text = screen(&mut app, 30);
    assert!(!text.contains("from Ashford"), "{text}");
    let mut empty = bare_app();
    let text = screen(&mut empty, 30);
    assert!(text.contains("No saved transport yet."), "{text}");
    assert!(text.contains("a saves a result."), "{text}");
    let text = screen(&mut empty, 7);
    assert!(text.contains("departs now"), "{text}");
    assert!(!text.contains("No saved transport"), "{text}");
    let mut results = bare_app();
    results.results = Some(Results {
        search: list_search(),
        found: vec![found("2026-05-18T06:12:00Z", "2026-05-18T08:00:00Z")],
        cursor: 0,
    });
    let text = screen(&mut results, 30);
    assert!(text.contains("Results"), "{text}");
}
