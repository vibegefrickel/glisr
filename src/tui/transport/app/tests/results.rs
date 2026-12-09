//! The results of a search: the end of the search, the cursor over the results, `a` and Enter,
//! which save a result, and the link of a result of a search that `gt` filled.

use super::*;
use crate::tui::transport::keys::Action;

/// The app with three results of the search of Ridge Trail, the focus on the right pane.
fn with_results(way: Option<Way>) -> App {
    let mut app = app();
    let search = Search {
        way,
        ..list_search()
    };
    app.searching = Some(search.clone());
    app.found(
        search,
        Ok(vec![
            found("2026-05-18T06:12:00Z", "2026-05-18T08:00:00Z"),
            found("2026-05-18T07:12:00Z", "2026-05-18T09:00:00Z"),
            found("2026-05-18T08:12:00Z", "2026-05-18T10:00:00Z"),
        ]
        .into()),
    );
    app
}

fn saved_draft(command: Option<Command>) -> (TripDraft, Option<Way>) {
    match command {
        Some(Command::Save(draft, way, _)) => (*draft, way),
        other => panic!("no save: {other:?}"),
    }
}

#[test]
fn the_results_show_at_the_search_with_the_focus_on_the_right_pane() {
    let mut app = app();
    app.select_transport(TransportId(3));
    let mut results = with_results(None);
    assert_eq!(results.searching, None);
    assert!(results.on_search());
    assert_eq!(results.pane, Pane::Detail);
    assert_eq!(results.shown_results().unwrap().found.len(), 3);
    results.apply(Action::Down);
    results.apply(Action::Down);
    results.apply(Action::Down);
    assert_eq!(results.results.as_ref().unwrap().cursor, 2);
    results.apply(Action::Up);
    assert_eq!(
        results.selected_result().unwrap().itinerary.departure,
        at("2026-05-18T07:12:00Z")
    );
    // On a transport, the results stay but do not show, and j k do not move them.
    app.results = results.results.clone();
    app.pane = Pane::Detail;
    app.apply(Action::Down);
    assert_eq!(app.results.as_ref().unwrap().cursor, 1);
    assert_eq!(app.shown_results(), None);
    assert_eq!(app.selected_result(), None);
}

#[test]
fn results_that_come_while_an_overlay_is_open_keep_the_cursor() {
    let mut app = app();
    app.select_transport(TransportId(3));
    app.overlay = Some(Overlay::Help);
    app.found(
        list_search(),
        Ok(vec![found("2026-05-18T06:12:00Z", "2026-05-18T08:00:00Z")].into()),
    );
    assert_eq!(app.selected_transport().unwrap().id, TransportId(3));
    assert_eq!(app.pane, Pane::List);
    assert!(app.results.is_some());
}

#[test]
fn a_failed_search_and_no_result_show_an_error() {
    let mut app = app();
    app.found(list_search(), Err("no network".to_owned()));
    assert_eq!(
        app.status.error.as_deref(),
        Some("the search failed: no network")
    );
    app.found(list_search(), Ok(Vec::new().into()));
    assert!(app.status.error.as_ref().unwrap().contains("found no trip"));
    assert_eq!(app.results, None);
}

#[test]
fn a_and_enter_save_the_result_under_the_cursor_without_a_link() {
    let mut app = with_results(None);
    app.apply(Action::Down);
    let (draft, way) = saved_draft(app.apply(Action::Save));
    assert_eq!(way, None);
    assert_eq!(draft.origin, "Ashford");
    assert_eq!(draft.destination, "Example Village");
    assert_eq!(draft.itinerary.departure, at("2026-05-18T07:12:00Z"));
    assert!(draft.json.contains("07:12"));
    let (draft, _) = saved_draft(app.apply(Action::Enter));
    assert_eq!(draft.itinerary.departure, at("2026-05-18T07:12:00Z"));
}

#[test]
fn a_saves_the_same_connection_before_and_after_among_all_pages_of_the_search() {
    let mut app = with_results(None);
    let time =
        |json: &Option<String>, time: &str| json.as_ref().is_some_and(|json| json.contains(time));
    // An ICE at 06:40 and a bus at 07:30 are closer, but other rides: the RE 9 before and after
    // wins.
    let mut ice = found("2026-05-18T06:40:00Z", "2026-05-18T07:50:00Z");
    ice.itinerary.legs[0].mode = "HIGHSPEED_RAIL".to_owned();
    ice.itinerary.legs[0].line = Some("ICE 1601".to_owned());
    let mut bus = found("2026-05-18T07:30:00Z", "2026-05-18T09:30:00Z");
    bus.itinerary.legs[0].mode = "BUS".to_owned();
    let results = app.results.as_mut().unwrap();
    results.all.extend([ice, bus]);
    app.apply(Action::Down);
    let (draft, _) = saved_draft(app.apply(Action::Save));
    assert!(
        time(&draft.neighbours.earlier, "06:12"),
        "{:?}",
        draft.neighbours
    );
    assert!(
        time(&draft.neighbours.later, "08:12"),
        "{:?}",
        draft.neighbours
    );
    // The first result finds its earlier one on the page before the list.
    let results = app.results.as_mut().unwrap();
    results
        .all
        .push(found("2026-05-18T05:12:00Z", "2026-05-18T07:00:00Z"));
    results.cursor = 0;
    let (draft, _) = saved_draft(app.apply(Action::Save));
    assert!(time(&draft.neighbours.earlier, "05:12"));
    assert!(time(&draft.neighbours.later, "07:12"));
    // Without the same connection after it, the last result keeps no later one.
    app.results.as_mut().unwrap().cursor = 2;
    let (draft, _) = saved_draft(app.apply(Action::Save));
    assert!(time(&draft.neighbours.earlier, "07:12"));
    assert_eq!(draft.neighbours.later, None);
}

#[test]
fn a_result_that_equals_a_saved_transport_is_not_saved_again() {
    let mut app = with_results(None);
    let (draft, _) = saved_draft(app.apply(Action::Save));
    // The result equals the way back of a saved transport.
    let mut trips = app.transports.clone();
    trips.push(Transport {
        back: Some(Trip {
            neighbours: crate::model::Neighbours::default(),
            origin: draft.origin.clone(),
            destination: draft.destination.clone(),
            itinerary: draft.itinerary,
            fetched_at: noon(),
        }),
        ..transport(9, "2026-04-02T08:00:00Z", None)
    });
    app.set_transports(trips.clone());
    assert_eq!(app.apply(Action::Save), None);
    assert_eq!(app.status.text, "This result is already saved.");
    // Another result, or the same times between other places, saves.
    app.apply(Action::Down);
    assert!(app.apply(Action::Save).is_some());
    app.apply(Action::Up);
    trips.last_mut().unwrap().back.as_mut().unwrap().destination = "Fernhill".to_owned();
    app.set_transports(trips);
    assert!(app.apply(Action::Save).is_some());
}

#[test]
fn a_without_shown_results_says_how_to_search() {
    let mut app = app();
    assert_eq!(app.apply(Action::Save), None);
    assert_eq!(app.status.text, "a saves a result: s searches");
}

#[test]
fn the_result_of_a_search_of_gt_makes_a_transport_of_the_adventure() {
    let mut app = with_results(Some(Way::There(AdventureId(3))));
    let (_, way) = saved_draft(app.apply(Action::Save));
    assert_eq!(way, Some(Way::There(AdventureId(3))));
}

#[test]
fn an_adventure_with_a_transport_asks_before_the_new_transport_takes_it() {
    let mut app = with_results(Some(Way::There(AdventureId(1))));
    assert_eq!(app.apply(Action::Save), None);
    assert_eq!(app.mode(), Mode::Confirm);
    let Some(Overlay::Question(question)) = &app.overlay else {
        panic!("no question");
    };
    assert_eq!(
        question.text,
        "\"Ridge Trail\" has the transport Ashford → Example Village on Mon 18 May 06:12. Replace \
         it?"
    );
    assert_eq!(question.view().answers, [('y', "replace")]);
    assert_eq!(app.question_key(&key(KeyCode::Char('n'))), None);
    assert_eq!(app.mode(), Mode::Confirm);
    let (draft, way) = saved_draft(app.question_key(&key(KeyCode::Char('y'))));
    assert_eq!(way, Some(Way::There(AdventureId(1))));
    assert_eq!(draft.itinerary.departure, at("2026-05-18T06:12:00Z"));
    app.apply(Action::Save);
    assert_eq!(app.question_key(&key(KeyCode::Esc)), None);
    assert_eq!(app.overlay, None);
    assert_eq!(app.question_key(&key(KeyCode::Char('y'))), None);
}

#[test]
fn a_of_a_way_back_asks_before_it_replaces_the_old_way_back() {
    let mut app = with_results(Some(Way::Back(TransportId(3))));
    let (_, way) = saved_draft(app.apply(Action::Save));
    assert_eq!(way, Some(Way::Back(TransportId(3))));
    let mut app = with_results(Some(Way::Back(TransportId(1))));
    assert_eq!(app.apply(Action::Save), None);
    let Some(Overlay::Question(question)) = &app.overlay else {
        panic!("no question");
    };
    assert_eq!(
        question.text,
        "The transport has the way back Example Village → Ashford on Wed 20 May 15:00. Replace it?"
    );
    let (_, way) = saved_draft(app.question_key(&key(KeyCode::Char('y'))));
    assert_eq!(way, Some(Way::Back(TransportId(1))));
}

#[test]
fn a_saved_way_there_of_gt_fills_the_search_of_the_way_back() {
    let mut app = valley_with(None);
    gt(&mut app, AdventureId(3));
    let mut transports = app.transports.clone();
    transports.push(transport(6, "2026-06-14T05:00:00Z", Some(3)));
    app.set_transports(transports);
    app.saved(Some(Way::There(AdventureId(3))), TransportId(6), None);
    assert_eq!(
        app.status.text,
        "saved the way there of \"Valley Walk\": Enter searches the way back"
    );
    assert_eq!(app.form.from.text(), "Stop 6");
    assert_eq!(app.form.line.text(), "Ashford 15.6. by 18");
    assert_eq!(app.way(), Some(Way::Back(TransportId(6))));
    app.saved(Some(Way::Back(TransportId(6))), TransportId(6), None);
    assert_eq!(app.status.text, "saved the way back of \"Valley Walk\"");
    app.saved(None, TransportId(7), None);
    assert_eq!(app.status.text, "saved the transport");
}

/// The bare app with `transport` as its only transport.
fn valley_with(transport: Option<Transport>) -> App {
    let mut app = bare_app();
    app.set_transports(transport.into_iter().collect());
    app
}

#[test]
fn a_saved_way_there_outside_the_search_of_gt_fills_nothing() {
    let mut app = valley_with(Some(transport(6, "2026-06-14T05:00:00Z", Some(3))));
    app.saved(Some(Way::There(AdventureId(3))), TransportId(6), None);
    assert_eq!(app.status.text, "saved the way there of \"Valley Walk\"");
    assert_eq!(app.overlay, None);
}

#[test]
fn a_saved_way_back_ends_the_target_so_the_next_search_saves_a_new_transport() {
    let mut app = app();
    app.select_transport(TransportId(3));
    app.apply(Action::SearchBack);
    assert_eq!(app.way(), Some(Way::Back(TransportId(3))));
    app.saved(Some(Way::Back(TransportId(3))), TransportId(3), None);
    assert_eq!(app.form.target, None);
    type_in(&mut app, "Brookmere 18.5.2026 at 8");
    let search = search_of(app.search_key(&key(KeyCode::Enter)));
    assert_eq!(search.way, None);
    app.found(
        search,
        Ok(vec![found("2026-05-18T08:12:00Z", "2026-05-18T10:00:00Z")].into()),
    );
    let (_, way) = saved_draft(app.apply(Action::Save));
    assert_eq!(way, None);
}

#[test]
fn the_removal_of_a_transport_drops_the_way_back_of_its_search_and_its_results() {
    let mut app = app();
    app.select_transport(TransportId(3));
    app.apply(Action::SearchBack);
    let search = search_of(app.search_key(&key(KeyCode::Enter)));
    app.found(
        search,
        Ok(vec![found("2026-06-01T10:12:00Z", "2026-06-01T12:00:00Z")].into()),
    );
    assert_eq!(
        app.results.as_ref().unwrap().search.way,
        Some(Way::Back(TransportId(3)))
    );
    let mut transports = app.transports.clone();
    transports.retain(|transport| transport.id != TransportId(3));
    app.set_transports(transports.clone());
    assert_eq!(app.form.target, None);
    assert_eq!(app.results.as_ref().unwrap().search.way, None);
    let (_, way) = saved_draft(app.apply(Action::Save));
    assert_eq!(way, None);
    // The removal while the search runs: its results save a new transport too.
    let mut app = self::app();
    app.select_transport(TransportId(3));
    app.apply(Action::SearchBack);
    let search = search_of(app.search_key(&key(KeyCode::Enter)));
    app.searching = Some(search.clone());
    app.set_transports(transports.clone());
    app.found(
        search,
        Ok(vec![found("2026-06-01T10:12:00Z", "2026-06-01T12:00:00Z")].into()),
    );
    assert_eq!(app.results.as_ref().unwrap().search.way, None);
    assert!(app.gone_backs.is_empty());
    // A way back of a transport that stays keeps its target.
    app.select_transport(TransportId(4));
    app.apply(Action::SearchBack);
    app.set_transports(transports);
    assert_eq!(app.way(), Some(Way::Back(TransportId(4))));
}
