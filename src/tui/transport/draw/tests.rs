//! The screen of the Transport tab on a test backend: the search at the top, the transports under
//! it, the results and the legs on the right, the bar with the attribution, the message row, the
//! pickers and the help.

use crossterm::event::{KeyCode, KeyEvent};
use jiff::{Timestamp, tz::TimeZone};
use ratatui::{Terminal, backend::TestBackend};
use tuilibr::{frame::CellSize, terminal::start::Start, text_field::TextField};

use super::*;
use crate::{
    geo::search::Hit,
    model::{Coordinate, TransportId},
    transit::SOURCES,
    tui::transport::{
        app::{
            Field, KnownPlace, Results,
            tests::{app, bare_app, found, list_search, ridge_transport, transport},
        },
        keys::Action,
    },
};

/// The cell of the Kitty tests.
const CELL: CellSize = CellSize {
    width: 10,
    height: 20,
};

/// Draws `app` with `pictures` on a terminal of `width` × `height` cells.
fn drawn(
    app: &mut App,
    pictures: &mut PictureCache,
    width: u16,
    height: u16,
) -> Terminal<TestBackend> {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    let clock = Clock {
        now: Timestamp::UNIX_EPOCH,
        zone: TimeZone::UTC,
    };
    let mut bar = TabBar::new(Tab::Transport);
    terminal
        .draw(|frame| draw(frame, app, pictures, &clock, &mut bar))
        .unwrap();
    terminal
}

/// The screen of `app` without pictures at 140 columns, so the right groups of the bar show.
fn screen(app: &mut App, height: u16) -> String {
    let mut pictures = PictureCache::new(Start::without_kitty(), true);
    let terminal = drawn(app, &mut pictures, 140, height);
    frame::buffer::joined(terminal.backend().buffer())
}

#[test]
fn the_search_stays_at_the_top_and_the_transports_show_two_rows_each() {
    let mut app = app();
    let text = screen(&mut app, 30);
    assert!(text.contains("from home, Ashford"), "{text}");
    assert!(
        text.contains("to   a place, as Bern tomorrow around 11"),
        "{text}"
    );
    assert!(text.contains("     departs now"), "{text}");
    assert!(text.contains("Ashford ⇄ Example Village"), "{text}");
    assert!(
        text.contains("Mon 18 May 06:12 · back…  Ridge Trail"),
        "{text}"
    );
    assert!(text.contains("Mon 1 Jun 08:00 · 1:48 h · direct"), "{text}");
    assert!(
        text.contains("Sat 6 Sep 16:00 · 1:48 h…   Heath Day"),
        "{text}"
    );
    assert_eq!(app.layout.entries.len(), 4);
    assert_eq!(app.layout.search.height, 3);
    assert!(text.contains("Transports"), "{text}");
}

#[test]
fn only_the_transports_scroll_and_the_search_stays() {
    let mut app = app();
    app.apply(Action::Last);
    let text = screen(&mut app, 12);
    assert!(text.contains("from home, Ashford"), "{text}");
    assert!(text.contains("Stop 5"), "{text}");
    assert!(!text.contains("Stop 3"), "{text}");
    assert_eq!(app.scroll % 2, 0);
    assert!(app.layout.entries.iter().all(|(cursor, _)| *cursor > 2));
}

#[test]
fn the_right_pane_shows_the_kind_the_facts_and_one_box_per_way() {
    let mut app = app();
    app.select_transport(TransportId(1));
    let text = screen(&mut app, 30);
    assert!(text.contains("there and back · \"Ridge Trail\""), "{text}");
    assert!(
        text.contains("there Mon 18 May 06:12 · 1:46 h · direct"),
        "{text}"
    );
    assert!(
        text.contains("back Wed 20 May 15:00 · 1:48 h · direct"),
        "{text}"
    );
    assert!(text.contains(" Way there "), "{text}");
    assert!(text.contains(" Way back "), "{text}");
    assert!(
        text.contains("15:00  RE 9  Fernhill → Ashford Hbf"),
        "{text}"
    );
    assert!(text.contains("x remove · A unlink · g r routes"), "{text}");
    app.apply(Action::Right);
    let text = screen(&mut app, 30);
    assert!(text.contains("j k way · o d bahn.de"), "{text}");
    app.select_transport(TransportId(3));
    let text = screen(&mut app, 30);
    assert!(text.contains("one way · no adventure"), "{text}");
    assert!(text.contains("R searches the way back"), "{text}");
    assert!(!text.contains(" Way back "), "{text}");
    assert!(text.contains("R way back · x remove · A link"), "{text}");
    app.select_transport(TransportId(5));
    app.apply(Action::Left);
    let text = screen(&mut app, 30);
    assert!(text.contains("R way back · x remove · A unlink"), "{text}");
}

#[test]
fn a_transport_back_from_another_place_shows_both_boxes_with_one_free_row_between() {
    let mut app = bare_app();
    let mut traverse = ridge_transport(true);
    let back = traverse.back.as_mut().unwrap();
    "Glenwood".clone_into(&mut back.origin);
    "Glenwood Bf".clone_into(&mut back.itinerary.legs[0].from.name);
    app.set_transports(vec![traverse]);
    app.select_transport(TransportId(1));
    let text = screen(&mut app, 30);
    assert!(
        text.contains("Ashford → Example Village · Glenwood → Ashford"),
        "{text}"
    );
    assert!(text.contains("back from another place"), "{text}");
    assert!(!text.contains("on the track"), "{text}");
    // Each box takes the rows of its one leg: the border, the summary and the leg.
    let mut pictures = PictureCache::new(Start::without_kitty(), true);
    let rows = frame::buffer::rows(drawn(&mut app, &mut pictures, 140, 30).backend().buffer());
    let there = rows
        .iter()
        .position(|row| row.contains(" Way there "))
        .unwrap();
    assert!(rows[there + 3].contains('└'), "{text}");
    assert!(!rows[there + 4].contains(['┌', '└']), "{text}");
    assert!(rows[there + 5].contains(" Way back "), "{text}");
    app.apply(Action::Right);
    let text = screen(&mut app, 30);
    assert!(text.contains("j k way · o d bahn.de"), "{text}");
}

#[test]
fn a_transport_without_legs_says_so() {
    let mut app = bare_app();
    let mut broken = transport(1, "2026-05-18T06:12:00Z", None);
    broken.there.itinerary.legs.clear();
    app.set_transports(vec![broken]);
    app.select_transport(TransportId(1));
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
            way: Some(crate::model::Way::There(crate::model::AdventureId(1))),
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
    assert!(text.contains("Mon 18 May · 2 results"), "{text}");
    assert!(text.contains("the way there of \"Ridge Trail\""), "{text}");
    assert!(
        text.contains("a saves the result under the cursor"),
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
    let mut pictures = PictureCache::new(Start::without_kitty(), true);
    for (pane, ground) in [
        (Pane::List, frame::selection()),
        (Pane::Detail, frame::unfocused_selection()),
    ] {
        let mut app = app();
        app.cursor = 0;
        app.pane = pane;
        let terminal = drawn(&mut app, &mut pictures, 140, 30);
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
    assert!(text.contains("to   Ashford"), "{text}");
    assert!(
        text.contains("tab from / to · → completion · ↑ ↓ day"),
        "{text}"
    );
    app.search_key(&KeyEvent::from(KeyCode::Tab));
    app.search_key(&KeyEvent::from(KeyCode::Char('B')));
    let text = screen(&mut app, 30);
    assert!(text.contains("from Brookmere"), "{text}");
}

#[test]
fn the_search_shows_the_start_the_line_and_the_read_moment_under_it() {
    let mut app = app();
    app.apply(Action::EditSearch);
    app.form.line = "Bern tomorrow around 11".into();
    let text = screen(&mut app, 30);
    // The rows join without a break, so the order of the texts is the order of the rows.
    let position = |needle: &str| text.find(needle).unwrap_or_else(|| panic!("{text}"));
    let start = position("from home, Ashford");
    let line = position("to   Bern tomorrow around 11");
    let reading = position("     Mon 11 May, departs from 10:30");
    assert!(start < line && line < reading, "{text}");
    app.form.from = "Example Village".into();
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
    app.form.from = TextField::default();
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
    app.select_transport(TransportId(1));
    let text = screen(&mut app, 30);
    assert!(text.contains(&crate::tui::tabs::group_text()), "{text}");
    assert!(text.contains(SOURCES), "{text}");
    assert!(text.contains("Ridge Trail"), "{text}");
}

#[test]
fn the_question_the_pickers_and_the_help_draw() {
    let mut app = app();
    app.select_transport(TransportId(3));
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
        filter: TextField::default(),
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
    assert!(text.contains("Stop 3"), "{text}");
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

#[test]
fn each_whole_transport_shows_the_icon_of_the_kind_that_takes_the_most_time() {
    let mut app = app();
    for leg in &mut app.transports[1].there.itinerary.legs {
        leg.mode = "BUS".to_owned();
    }
    let ridge = &mut app.transports[2];
    ridge.there.itinerary.legs.clear();
    ridge.back = None;
    let mut pictures = PictureCache::new(Start::for_kitty(CELL), true);
    drawn(&mut app, &mut pictures, 140, 30);
    let placed = pictures.placed();
    let icons: Vec<_> = placed.iter().map(|(key, _)| key.icon).collect();
    assert_eq!(icons.len(), 4, "{placed:?}");
    for icon in [Icon::Train, Icon::Bus, Icon::Path] {
        assert!(icons.contains(&icon), "{icon:?}: {icons:?}");
    }
    assert!(
        placed.iter().all(|(_, cells)| cells.height == 2),
        "{placed:?}"
    );
    // The header of the selected bus transport shows the bus in the box of 4 rows.
    app.select_transport(app.transports[1].id);
    drawn(&mut app, &mut pictures, 140, 30);
    let header: Vec<_> = pictures
        .placed()
        .into_iter()
        .filter(|(_, cells)| cells.height == 4)
        .map(|(key, _)| key.icon)
        .collect();
    assert_eq!(header, [Icon::Bus]);
    // An odd pane draws no cut entry: the picture of a cut entry cannot clip.
    let mut pictures = PictureCache::new(Start::for_kitty(CELL), true);
    drawn(&mut app, &mut pictures, 140, 12);
    assert_eq!(app.layout.entries.len(), 2);
    assert_eq!(pictures.placed().len(), 2);
}

#[test]
fn the_right_pane_keeps_a_free_cell_at_its_border_and_a_free_row_above_the_legs() {
    let mut app = app();
    app.found(
        list_search(),
        Ok(vec![found("2026-05-18T06:12:00Z", "2026-05-18T08:00:00Z")]),
    );
    let mut pictures = PictureCache::new(Start::without_kitty(), true);
    // A low pane gets the header of one row.
    let terminal = drawn(&mut app, &mut pictures, 120, 9);
    let text = frame::buffer::joined(terminal.backend().buffer());
    assert!(
        text.contains("Ashford → Example Village · Mon 18 May · 1 result · a saves"),
        "{text}"
    );
    let terminal = drawn(&mut app, &mut pictures, 120, 24);
    let rows = frame::buffer::rows(terminal.backend().buffer());
    let result = rows
        .iter()
        .position(|row| row.contains("06:12–08:00"))
        .unwrap();
    assert!(rows[result].ends_with("1:48 h · direct │"), "{rows:#?}");
    // The rule under the header joins the box of the pane.
    assert!(rows[result - 1].ends_with("─┤"), "{rows:#?}");
    assert!(rows[result - 1].contains("├─"), "{rows:#?}");
    // The right pane starts at the second corner of the top row.
    let column = rows[0]
        .chars()
        .skip(1)
        .position(|cell| cell == '╭')
        .unwrap()
        + 1;
    let free: String = rows[result + 1].chars().skip(column + 1).collect();
    assert!(free.trim_end_matches('│').trim().is_empty(), "{rows:#?}");
    assert!(
        rows[result + 2].contains("┌ Legs of the result"),
        "{rows:#?}"
    );
    assert!(rows[result + 2].ends_with("┐ │"), "{rows:#?}");
    assert!(
        rows[result + 3].contains("││ Mon 18 May 06:12"),
        "{rows:#?}"
    );
}
