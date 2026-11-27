//! The state of the Transport tab with the invented adventures of the Routes tab: the list, the
//! boxes, `f` with its prompts and the picker, `x`, `od`, `ol`, `gr` and the mouse.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use jiff::Timestamp;

use super::*;
use crate::{
    model::{Coordinate, Itinerary, Leg, TransitStop},
    transit::{Query, booking},
    tui::routes::app::tests::adventures,
};

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

/// A starred place, home.
pub(crate) fn home() -> Place {
    Place {
        latitude: 51.34,
        longitude: 12.37,
        name: Some("Ashford, Example County".to_owned()),
        country: None,
        starred: true,
    }
}

/// The app in UTC on the invented adventures. The list is Valley Walk, Lake Loop, Ridge Trail
/// and Heath Day.
pub(crate) fn app() -> App {
    App::new(adventures(), Layout::Maximal, TimeZone::UTC)
}

/// The app on Ridge Trail, with both dates and both tracks, and with home.
fn on_ridge() -> App {
    let mut app = app();
    app.places = vec![home()];
    app.select_adventure(AdventureId(1));
    app
}

fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::from(code)
}

/// Types `text` into the open dialog, after a clear of the field.
fn type_in(app: &mut App, text: &str) {
    let clear = KeyEvent::new(KeyCode::Char('u'), KeyModifiers::CONTROL);
    app.dialog_key(&clear);
    for character in text.chars() {
        app.dialog_key(&key(KeyCode::Char(character)));
    }
}

/// An itinerary of one ride at `departure`.
pub(crate) fn itinerary(departure: &str, arrival: &str) -> Itinerary {
    let stop = |name: &str| TransitStop {
        name: name.to_owned(),
        platform: None,
    };
    Itinerary {
        departure: at(departure),
        arrival: at(arrival),
        transfers: 0,
        legs: vec![Leg {
            mode: "REGIONAL_RAIL".to_owned(),
            line: Some("RE 9".to_owned()),
            from: stop("Ashford Hbf"),
            to: stop("Fernhill"),
            departure: at(departure),
            arrival: at(arrival),
        }],
    }
}

fn found(departure: &str, arrival: &str) -> Found {
    Found {
        itinerary: itinerary(departure, arrival),
        json: format!("{{\"startTime\": \"{departure}\"}}"),
    }
}

/// A stored trip of Ridge Trail.
fn ridge_trip(direction: Direction) -> Trip {
    Trip {
        adventure: AdventureId(1),
        direction,
        origin: "Ashford".to_owned(),
        destination: "Example Village".to_owned(),
        itinerary: itinerary("2026-05-18T06:12:00Z", "2026-05-18T08:00:00Z"),
        fetched_at: at("2026-05-01T10:00:00Z"),
    }
}

/// `f` and Enter on the prompt with `time`.
fn search(app: &mut App, time: &str) -> Option<Command> {
    assert_eq!(app.apply(Action::Search), None);
    type_in(app, time);
    app.dialog_key(&key(KeyCode::Enter))
}

#[test]
fn the_list_has_the_two_groups_and_keeps_the_selection_over_new_adventures() {
    let mut app = app();
    let names: Vec<&str> = (0..4)
        .map(|index| app.adventure_at(index).unwrap().name.as_str())
        .collect();
    assert_eq!(
        names,
        ["Valley Walk", "Lake Loop", "Ridge Trail", "Heath Day"]
    );
    assert_eq!(app.group_count(AdventureStatus::Planned), 2);
    assert_eq!(app.group_count(AdventureStatus::Done), 2);
    app.apply(Action::Down);
    app.apply(Action::Down);
    assert_eq!(app.selected().unwrap().id, AdventureId(1));
    let mut fewer = adventures();
    fewer.remove(1);
    app.set_adventures(fewer);
    assert_eq!(app.selected().unwrap().id, AdventureId(1));
    app.apply(Action::Last);
    assert_eq!(app.selected().unwrap().name, "Heath Day");
    app.apply(Action::Down);
    assert_eq!(app.selected().unwrap().name, "Heath Day");
    app.apply(Action::First);
    app.apply(Action::Up);
    assert_eq!(app.cursor, 0);
}

#[test]
fn tab_changes_the_box_and_j_and_k_pick_a_box_in_the_trips_pane() {
    let mut app = app();
    assert_eq!(app.direction, Direction::Outbound);
    app.apply(Action::NextBox);
    assert_eq!(app.direction, Direction::Return);
    app.apply(Action::Right);
    assert_eq!(app.pane, Pane::Trips);
    app.apply(Action::Up);
    assert_eq!(app.direction, Direction::Outbound);
    app.apply(Action::Down);
    assert_eq!(app.direction, Direction::Return);
    assert_eq!(app.cursor, 0);
    app.apply(Action::Back);
    assert_eq!(app.pane, Pane::Adventures);
    app.apply(Action::Enter);
    assert_eq!(app.pane, Pane::Trips);
    app.apply(Action::Left);
    assert_eq!(app.pane, Pane::Adventures);
}

#[test]
fn the_layout_keys_the_help_and_quit() {
    let mut app = app();
    app.apply(Action::ToggleList);
    assert!(!app.panes.list_shown());
    assert_eq!(app.pane, Pane::Trips);
    app.apply(Action::Left);
    assert!(app.panes.list_shown());
    app.apply(Action::ToggleLayout);
    assert_eq!(app.panes.layout(), Layout::Minimal);
    app.apply(Action::Help);
    assert_eq!(app.mode(), Mode::Help);
    assert!(app.takes_letters());
    assert_eq!(app.apply(Action::Quit), Some(Command::Quit));
}

#[test]
fn f_searches_from_home_to_the_start_at_the_typed_time() {
    let mut app = on_ridge();
    let Some(Command::Search(search)) = search(&mut app, "d 7:30") else {
        panic!("no search");
    };
    let start = Coordinate {
        latitude: 50.0,
        longitude: 10.0,
    };
    let home_point = Coordinate {
        latitude: 51.34,
        longitude: 12.37,
    };
    assert_eq!(
        *search,
        Search {
            adventure: AdventureId(1),
            direction: Direction::Outbound,
            origin: "Ashford".to_owned(),
            destination: "Example Village".to_owned(),
            query: Query {
                from: home_point,
                to: start,
                time: at("2026-05-18T07:30:00Z"),
                arrive_by: false,
            },
        }
    );
}

#[test]
fn the_return_trip_goes_from_the_end_to_home_on_the_end_date() {
    let mut app = on_ridge();
    app.apply(Action::NextBox);
    let Some(Command::Search(search)) = search(&mut app, "a 18:00") else {
        panic!("no search");
    };
    assert_eq!(search.direction, Direction::Return);
    assert_eq!(search.origin, "Example Village");
    assert_eq!(search.destination, "Ashford");
    assert!(search.query.arrive_by);
    assert_eq!(search.query.time, at("2026-05-20T18:00:00Z"));
    assert!((search.query.from.latitude - 50.09).abs() < 1e-9);
    assert!((search.query.to.latitude - 51.34).abs() < 1e-9);
}

#[test]
fn the_prompt_starts_with_a_default_time_or_the_stored_departure() {
    let mut app = on_ridge();
    app.apply(Action::Search);
    let Some(Overlay::Prompt(prompt)) = &app.overlay else {
        panic!("no prompt");
    };
    assert_eq!(prompt.field.text(), "d 7:00");
    assert_eq!(prompt.kind.label(), "outbound, d 7:00 or a 10:00: ");
    assert_eq!(app.mode(), Mode::Edit);
    app.dialog_key(&key(KeyCode::Esc));
    assert_eq!(app.overlay, None);
    app.trips = vec![ridge_trip(Direction::Return)];
    app.apply(Action::NextBox);
    app.apply(Action::Search);
    let Some(Overlay::Prompt(prompt)) = &app.overlay else {
        panic!("no prompt");
    };
    assert_eq!(prompt.field.text(), "d 6:12");
    assert_eq!(prompt.kind.label(), "return, d 15:00 or a 18:00: ");
}

#[test]
fn f_needs_a_track_and_the_date_of_the_box() {
    let mut app = app();
    app.places = vec![home()];
    app.select_adventure(AdventureId(2));
    app.apply(Action::Search);
    assert_eq!(app.overlay, None);
    assert!(app.status.error.as_deref().unwrap().contains("no track"));
    app.select_adventure(AdventureId(3));
    app.apply(Action::Search);
    assert!(matches!(app.overlay, Some(Overlay::Prompt(_))));
    app.overlay = None;
    app.apply(Action::NextBox);
    app.apply(Action::Search);
    assert_eq!(app.overlay, None);
    assert!(app.status.error.as_deref().unwrap().contains("no dates"));
}

#[test]
fn a_bad_time_closes_the_prompt_with_the_format() {
    let mut app = on_ridge();
    assert_eq!(search(&mut app, "soon"), None);
    assert_eq!(app.overlay, None);
    assert!(app.status.error.as_deref().unwrap().contains("type d 7:00"));
}

#[test]
fn without_home_the_search_asks_for_a_place_of_weather_or_coordinates() {
    let mut app = on_ridge();
    let mut unstarred = home();
    unstarred.starred = false;
    app.places = vec![unstarred];
    assert_eq!(search(&mut app, "d 8:00"), None);
    let Some(Overlay::Prompt(prompt)) = &app.overlay else {
        panic!("no home prompt");
    };
    assert_eq!(
        prompt.kind.label(),
        "home, a place of Weather or lat, lon: "
    );
    type_in(&mut app, "ashford");
    let Some(Command::Search(search)) = app.dialog_key(&key(KeyCode::Enter)) else {
        panic!("no search");
    };
    assert_eq!(search.origin, "Ashford");
    assert_eq!(search.query.time, at("2026-05-18T08:00:00Z"));
    app.apply(Action::Search);
    type_in(&mut app, "d 8:00");
    app.dialog_key(&key(KeyCode::Enter));
    type_in(&mut app, "51.5, 12.5");
    let Some(Command::Search(search)) = app.dialog_key(&key(KeyCode::Enter)) else {
        panic!("no search");
    };
    assert!((search.query.from.longitude - 12.5).abs() < 1e-9);
    assert_eq!(search.origin, "51.5000, 12.5000");
}

#[test]
fn an_unknown_home_and_bad_coordinates_are_errors() {
    let mut app = on_ridge();
    app.places.clear();
    for (text, error) in [
        ("Nowhere", "no place \"Nowhere\""),
        ("", "no place \"\""),
        ("95, 10", "latitude"),
    ] {
        search(&mut app, "d 8:00");
        type_in(&mut app, text);
        assert_eq!(app.dialog_key(&key(KeyCode::Enter)), None);
        assert!(
            app.status.error.as_deref().unwrap().contains(error),
            "{text}: {:?}",
            app.status.error
        );
    }
}

#[test]
fn a_running_search_blocks_a_second_one() {
    let mut app = on_ridge();
    let Some(Command::Search(running)) = search(&mut app, "d 7:00") else {
        panic!("no search");
    };
    app.searching = Some(*running);
    assert_eq!(app.apply(Action::Search), None);
    assert_eq!(app.overlay, None);
    assert!(
        app.status
            .error
            .as_deref()
            .unwrap()
            .contains("a search runs")
    );
}

/// The search of Ridge Trail, as `f` builds it.
fn ridge_search(app: &mut App) -> Search {
    let Some(Command::Search(search)) = search(app, "d 7:00") else {
        panic!("no search");
    };
    *search
}

#[test]
fn the_results_open_the_picker_and_enter_stores_the_choice() {
    let mut app = on_ridge();
    let running = ridge_search(&mut app);
    app.searching = Some(running.clone());
    app.select_adventure(AdventureId(3));
    let results = vec![
        found("2026-05-18T06:12:00Z", "2026-05-18T08:00:00Z"),
        found("2026-05-17T22:00:00Z", "2026-05-18T07:00:00Z"),
    ];
    app.found(running, Ok(results.clone()));
    assert_eq!(app.searching, None);
    assert_eq!(app.mode(), Mode::Pick);
    assert_eq!(app.selected().unwrap().id, AdventureId(1));
    let picker = app.picker().unwrap();
    let labels: Vec<String> = app
        .picker_choices(picker)
        .into_iter()
        .map(|choice| choice.label)
        .collect();
    assert_eq!(
        labels,
        ["06:12–08:00  RE 9", "Sun 17 May 22:00–07:00  RE 9"]
    );
    assert_eq!(app.picker_key(&key(KeyCode::Down)), None);
    let Some(Command::Save(id, draft)) = app.picker_key(&key(KeyCode::Enter)) else {
        panic!("no save");
    };
    assert_eq!(id, AdventureId(1));
    assert_eq!(draft.direction, Direction::Outbound);
    assert_eq!(draft.origin, "Ashford");
    assert_eq!(draft.itinerary, results[1].itinerary);
    assert_eq!(draft.json, results[1].json);
    assert_eq!(app.overlay, None);
}

#[test]
fn the_filter_of_the_picker_narrows_the_results_and_esc_closes_it() {
    let mut app = on_ridge();
    let running = ridge_search(&mut app);
    app.found(
        running,
        Ok(vec![found("2026-05-18T06:12:00Z", "2026-05-18T08:00:00Z")]),
    );
    for character in "xyz".chars() {
        assert_eq!(app.picker_key(&key(KeyCode::Char(character))), None);
    }
    let picker = app.picker().unwrap();
    assert!(app.picker_choices(picker).is_empty());
    assert_eq!(app.picker_key(&key(KeyCode::Enter)), None);
    assert!(app.picker().is_some());
    assert_eq!(app.picker_key(&key(KeyCode::Esc)), None);
    assert_eq!(app.overlay, None);
    assert_eq!(app.picker_key(&key(KeyCode::Enter)), None);
}

#[test]
fn an_error_or_no_result_shows_in_the_message_row() {
    let mut app = on_ridge();
    let running = ridge_search(&mut app);
    app.found(
        running.clone(),
        Err("request to example.org: HTTP status 500".to_owned()),
    );
    assert_eq!(app.overlay, None);
    assert!(
        app.status
            .error
            .as_deref()
            .unwrap()
            .contains("the search failed: request")
    );
    app.found(running, Ok(Vec::new()));
    assert!(
        app.status
            .error
            .as_deref()
            .unwrap()
            .contains("found no trip")
    );
}

#[test]
fn x_asks_before_it_removes_the_trip_of_the_box() {
    let mut app = on_ridge();
    app.apply(Action::Remove);
    assert_eq!(app.overlay, None);
    assert_eq!(
        app.status.error.as_deref(),
        Some("\"Ridge Trail\" has no outbound trip")
    );
    app.trips = vec![ridge_trip(Direction::Outbound)];
    app.apply(Action::Remove);
    assert_eq!(app.mode(), Mode::Confirm);
    let Some(Overlay::Question(question)) = &app.overlay else {
        panic!("no question");
    };
    assert_eq!(
        question.view().text,
        "Remove the outbound trip of \"Ridge Trail\"?"
    );
    assert_eq!(app.dialog_key(&key(KeyCode::Char('n'))), None);
    assert!(app.overlay.is_some());
    assert_eq!(
        app.dialog_key(&key(KeyCode::Char('y'))),
        Some(Command::Remove(AdventureId(1), Direction::Outbound))
    );
    app.apply(Action::Remove);
    assert_eq!(app.dialog_key(&key(KeyCode::Esc)), None);
    assert_eq!(app.overlay, None);
}

#[test]
fn o_d_o_l_and_g_r_open_the_sites_and_the_routes_tab() {
    let mut app = on_ridge();
    assert_eq!(
        app.apply(Action::OpenBahn),
        Some(Command::Open(booking::BAHN_SEARCH.to_owned()))
    );
    app.trips = vec![ridge_trip(Direction::Outbound)];
    let Some(Command::Open(url)) = app.apply(Action::OpenBahn) else {
        panic!("no URL");
    };
    assert!(url.contains("so=Ashford%20Hbf&zo=Fernhill"), "{url}");
    assert!(url.contains("hd=2026-05-18T06:12:00"), "{url}");
    assert_eq!(
        app.apply(Action::OpenLde),
        Some(Command::Open(booking::LDE_PLANNER.to_owned()))
    );
    assert_eq!(
        app.apply(Action::OpenRoutes),
        Some(Command::Navigate(Navigate::Routes(AdventureId(1))))
    );
}

#[test]
fn without_adventures_the_keys_do_nothing() {
    let mut app = App::new(Vec::new(), Layout::Maximal, TimeZone::UTC);
    assert_eq!(app.apply(Action::Search), None);
    assert_eq!(app.apply(Action::OpenBahn), None);
    assert_eq!(app.apply(Action::OpenRoutes), None);
    app.apply(Action::Remove);
    assert_eq!(app.overlay, None);
    assert!(app.status.error.is_none());
    assert_eq!(app.dialog_key(&key(KeyCode::Enter)), None);
}

#[test]
fn a_click_selects_an_entry_or_a_box_and_the_wheel_moves_the_list() {
    let mut app = app();
    app.layout.adventures = Rect::new(0, 0, 30, 20);
    app.layout.entries = vec![(0, Rect::new(0, 1, 30, 2)), (2, Rect::new(0, 7, 30, 2))];
    app.layout.boxes = vec![
        (Direction::Outbound, Rect::new(31, 2, 40, 8)),
        (Direction::Return, Rect::new(31, 10, 40, 8)),
    ];
    let mouse = |kind, column, row| MouseEvent {
        kind,
        column,
        row,
        modifiers: KeyModifiers::NONE,
    };
    let click = MouseEventKind::Down(MouseButton::Left);
    app.mouse(mouse(click, 3, 8));
    assert_eq!(app.cursor, 2);
    app.mouse(mouse(click, 40, 12));
    assert_eq!(app.direction, Direction::Return);
    assert_eq!(app.pane, Pane::Trips);
    app.mouse(mouse(click, 3, 2));
    assert_eq!(app.cursor, 0);
    assert_eq!(app.pane, Pane::Adventures);
    app.mouse(mouse(MouseEventKind::ScrollDown, 3, 5));
    assert_eq!(app.cursor, 1);
    app.mouse(mouse(MouseEventKind::ScrollUp, 3, 5));
    assert_eq!(app.cursor, 0);
    app.mouse(mouse(MouseEventKind::ScrollDown, 50, 5));
    assert_eq!(app.cursor, 0);
    app.mouse(mouse(click, 80, 30));
    assert_eq!(app.cursor, 0);
}

#[test]
fn the_scroll_keeps_both_rows_of_the_selected_entry() {
    let mut app = app();
    app.rows = 4;
    app.cursor = 3;
    app.keep_cursor_visible();
    assert_eq!(app.entry_line(3), 9);
    assert_eq!(app.scroll, 7);
    app.cursor = 0;
    app.keep_cursor_visible();
    assert_eq!(app.scroll, 0);
}

#[test]
fn results_wait_under_a_question_and_open_when_it_closes() {
    let mut app = on_ridge();
    app.trips = vec![ridge_trip(Direction::Outbound)];
    let running = ridge_search(&mut app);
    app.searching = Some(running.clone());
    app.apply(Action::Remove);
    app.select_adventure(AdventureId(3));
    app.found(
        running,
        Ok(vec![found("2026-05-18T06:12:00Z", "2026-05-18T08:00:00Z")]),
    );
    assert_eq!(app.mode(), Mode::Confirm);
    assert!(app.ready.is_some());
    assert_eq!(app.dialog_key(&key(KeyCode::Esc)), None);
    app.open_ready();
    assert_eq!(app.mode(), Mode::Pick);
    assert_eq!(app.selected().unwrap().id, AdventureId(1));
    assert!(app.ready.is_none());
    app.open_ready();
    assert_eq!(app.mode(), Mode::Pick);
}

#[test]
fn g_p_opens_the_linked_packing_list_and_a_removed_list_counts_as_no_link() {
    use crate::{
        model::{Grams, ListId},
        tui::links::PackingList,
    };
    let mut app = on_ridge();
    assert_eq!(app.apply(Action::OpenList), None);
    assert_eq!(app.status.text, "No packing list. p in Routes links one.");
    app.adventures[0].list_id = Some(ListId(7));
    app.status.clear();
    assert_eq!(app.apply(Action::OpenList), None);
    assert_eq!(app.status.text, "No packing list. p in Routes links one.");
    app.lists = vec![PackingList {
        id: ListId(7),
        name: "Ridge light".to_owned(),
        base: Grams::new(5310),
    }];
    assert_eq!(
        app.apply(Action::OpenList),
        Some(Command::Navigate(Navigate::Gear(ListId(7))))
    );
}

#[test]
fn g_t_of_the_routes_tab_selects_the_adventure_with_the_focus_on_the_list() {
    let mut app = app();
    app.pane = Pane::Trips;
    app.open_adventure(AdventureId(3));
    assert_eq!(app.selected().unwrap().id, AdventureId(3));
    assert_eq!(app.pane, Pane::Adventures);
    assert_eq!(app.status.error, None);
    // An adventure that is gone keeps the cursor and shows a message.
    app.open_adventure(AdventureId(99));
    assert_eq!(app.selected().unwrap().id, AdventureId(3));
    assert_eq!(app.status.error.as_deref(), Some("The adventure is gone."));
}

#[test]
fn the_picker_names_its_adventure_and_g_t_keeps_the_cursor_on_it() {
    let mut app = on_ridge();
    let running = ridge_search(&mut app);
    app.searching = Some(running.clone());
    let results = vec![found("2026-05-18T06:12:00Z", "2026-05-18T08:00:00Z")];
    app.found(running, Ok(results));
    let picker = app.picker().unwrap();
    assert_eq!(
        app.picker_title(picker),
        format!("{} · outbound · Ridge Trail", search::TRIP_PICKER_TITLE)
    );
    // `gt` to another adventure keeps the picker and the cursor on Ridge Trail.
    app.open_adventure(AdventureId(3));
    assert_eq!(app.selected().unwrap().id, AdventureId(1));
    assert!(app.picker().is_some());
    assert!(app.status.text.contains("Esc closes the open dialog"));
    let Some(Command::Save(id, _)) = app.picker_key(&key(KeyCode::Enter)) else {
        panic!("no save");
    };
    assert_eq!(id, AdventureId(1));
    // Without the picker, `gt` moves the cursor again.
    app.open_adventure(AdventureId(3));
    assert_eq!(app.selected().unwrap().id, AdventureId(3));
}
