//! The results of a search: the end of the search, the cursor over the results, `a` and Enter,
//! which save a result, and the link of a result of a search that `gt` filled.

use super::*;
use crate::tui::transport::keys::Action;

/// The app with three results of the search of Ridge Trail, the focus on the right pane.
fn with_results(attachment: Option<Attachment>) -> App {
    let mut app = app();
    let search = Search {
        attachment,
        ..list_search()
    };
    app.searching = Some(search.clone());
    app.found(
        search,
        Ok(vec![
            found("2026-05-18T06:12:00Z", "2026-05-18T08:00:00Z"),
            found("2026-05-18T07:12:00Z", "2026-05-18T09:00:00Z"),
            found("2026-05-18T08:12:00Z", "2026-05-18T10:00:00Z"),
        ]),
    );
    app
}

fn saved_draft(command: Option<Command>) -> (TripDraft, Option<Attachment>) {
    match command {
        Some(Command::Save(draft, attachment)) => (*draft, attachment),
        other => panic!("no save: {other:?}"),
    }
}

#[test]
fn the_results_show_at_the_search_with_the_focus_on_the_right_pane() {
    let mut app = app();
    app.select_trip(TripId(2));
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
    app.select_trip(TripId(2));
    app.overlay = Some(Overlay::Help);
    app.found(
        list_search(),
        Ok(vec![found("2026-05-18T06:12:00Z", "2026-05-18T08:00:00Z")]),
    );
    assert_eq!(app.selected_trip().unwrap().id, TripId(2));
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
    app.found(list_search(), Ok(Vec::new()));
    assert!(app.status.error.as_ref().unwrap().contains("found no trip"));
    assert_eq!(app.results, None);
}

#[test]
fn a_and_enter_save_the_result_under_the_cursor_without_a_link() {
    let mut app = with_results(None);
    app.apply(Action::Down);
    let (draft, attachment) = saved_draft(app.apply(Action::Save));
    assert_eq!(attachment, None);
    assert_eq!(draft.origin, "Ashford");
    assert_eq!(draft.destination, "Example Village");
    assert_eq!(draft.itinerary.departure, at("2026-05-18T07:12:00Z"));
    assert!(draft.json.contains("07:12"));
    let (draft, _) = saved_draft(app.apply(Action::Enter));
    assert_eq!(draft.itinerary.departure, at("2026-05-18T07:12:00Z"));
}

#[test]
fn a_result_that_equals_a_saved_transport_is_not_saved_again() {
    let mut app = with_results(None);
    let (draft, _) = saved_draft(app.apply(Action::Save));
    let mut trips = app.trips.clone();
    trips.push(Trip {
        id: TripId(9),
        attachment: None,
        origin: draft.origin.clone(),
        destination: draft.destination.clone(),
        itinerary: draft.itinerary,
        fetched_at: noon(),
    });
    app.set_trips(trips.clone());
    assert_eq!(app.apply(Action::Save), None);
    assert_eq!(app.status.text, "This result is already saved.");
    // Another result, or the same times between other places, saves.
    app.apply(Action::Down);
    assert!(app.apply(Action::Save).is_some());
    app.apply(Action::Up);
    trips.last_mut().unwrap().destination = "Fernhill".to_owned();
    app.set_trips(trips);
    assert!(app.apply(Action::Save).is_some());
}

#[test]
fn a_without_shown_results_says_how_to_search() {
    let mut app = app();
    assert_eq!(app.apply(Action::Save), None);
    assert_eq!(app.status.text, "a saves a result: s searches");
}

#[test]
fn the_result_of_a_search_of_gt_links_to_its_free_direction() {
    let mut app = with_results(Some(link(3, Direction::Outbound)));
    let (_, attachment) = saved_draft(app.apply(Action::Save));
    assert_eq!(attachment, Some(link(3, Direction::Outbound)));
}

#[test]
fn a_taken_direction_asks_before_the_new_transport_replaces_the_old_one() {
    let mut app = with_results(Some(link(1, Direction::Outbound)));
    assert_eq!(app.apply(Action::Save), None);
    assert_eq!(app.mode(), Mode::Confirm);
    let Some(Overlay::Question(question)) = &app.overlay else {
        panic!("no question");
    };
    assert_eq!(
        question.text,
        "\"Ridge Trail\" has the outbound transport Ashford → Stop 1 on Mon 18 May 06:12. Replace it?"
    );
    assert_eq!(question.view().answers, [('y', "replace")]);
    assert_eq!(app.question_key(&key(KeyCode::Char('n'))), None);
    assert_eq!(app.mode(), Mode::Confirm);
    let (draft, attachment) = saved_draft(app.question_key(&key(KeyCode::Char('y'))));
    assert_eq!(attachment, Some(link(1, Direction::Outbound)));
    assert_eq!(draft.itinerary.departure, at("2026-05-18T06:12:00Z"));
    app.apply(Action::Save);
    assert_eq!(app.question_key(&key(KeyCode::Esc)), None);
    assert_eq!(app.overlay, None);
    assert_eq!(app.question_key(&key(KeyCode::Char('y'))), None);
}

#[test]
fn a_saved_outbound_trip_of_gt_fills_the_search_of_the_return_trip() {
    let mut app = bare_app();
    gt(&mut app, AdventureId(3));
    let command = app.saved(Some(link(3, Direction::Outbound)));
    assert!(matches!(command, Some(Command::FindStops { .. })));
    assert!(
        app.status.text.contains("Enter searches the return"),
        "{}",
        app.status.text
    );
    assert_eq!(app.form.from.text(), "Example Village");
    assert_eq!(app.form.to.text(), "Ashford");
    assert_eq!(app.form.when.text(), "a 15.6.2026 18:00");
    assert_eq!(app.form.attachment(), Some(link(3, Direction::Return)));
    app.saved(Some(link(3, Direction::Return)));
    assert_eq!(
        app.status.text,
        "saved the return transport of \"Valley Walk\""
    );
    app.saved(None);
    assert_eq!(app.status.text, "saved the transport");
}

#[test]
fn a_saved_outbound_trip_with_a_return_trip_fills_nothing() {
    let mut app = app();
    app.form.target = Some(Target {
        attachment: link(1, Direction::Outbound),
        track: "Example Village".to_owned(),
    });
    app.saved(Some(link(1, Direction::Outbound)));
    assert_eq!(
        app.status.text,
        "saved the outbound transport of \"Ridge Trail\""
    );
    assert_eq!(app.overlay, None);
}
