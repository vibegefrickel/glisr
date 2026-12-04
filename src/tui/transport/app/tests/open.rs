//! `gt` of the Routes tab: the search of the missing direction, the outbound trip first, or the
//! first linked transport when both directions have one, and the link of a result.

use super::*;

#[test]
fn gt_with_both_directions_selects_the_first_linked_transport_of_the_adventure() {
    let mut app = app();
    app.overlay = Some(Overlay::Search);
    app.pane = Pane::Detail;
    app.open_adventure(AdventureId(1));
    assert_eq!(app.selected_trip().unwrap().id, TripId(1));
    assert_eq!(app.pane, Pane::List);
    assert_eq!(app.overlay, None);
    // Heath Day has only a return trip and no track: the search cannot fill, so its
    // transport shows.
    app.open_adventure(AdventureId(4));
    assert_eq!(app.selected_trip().unwrap().id, TripId(5));
    assert!(app.status.error.as_ref().unwrap().contains("no track"));
}

#[test]
fn gt_with_only_an_outbound_trip_fills_the_search_of_the_return_trip() {
    let mut app = app();
    let mut trips = app.trips.clone();
    trips.push(trip(
        6,
        "2026-06-14T05:00:00Z",
        Some(link(3, Direction::Outbound)),
    ));
    app.set_trips(trips);
    gt(&mut app, AdventureId(3));
    assert_eq!(app.overlay, Some(Overlay::Search));
    assert!(app.on_search());
    assert_eq!(app.start().unwrap().unwrap().text, "Example Village");
    assert_eq!(app.form.line.text(), "Ashford 15.6. by 18");
    assert_eq!(app.reading().as_deref(), Ok("Mon 15 Jun, arrives by 18:00"));
    let search = search_of(app.search_key(&key(KeyCode::Enter)));
    assert_eq!(search.origin, "Example Village");
    assert_eq!(search.destination, "Ashford");
    assert_eq!(search.attachment, Some(link(3, Direction::Return)));
    assert_eq!(search.query.from.latitude, 50.09);
    assert_eq!(search.query.to.latitude, 51.34);
    assert!(search.query.arrive_by);
    assert_eq!(search.query.time, at("2026-06-15T18:00:00Z"));
}

#[test]
fn gt_with_only_a_return_trip_fills_the_search_of_the_outbound_trip() {
    let mut app = app();
    let mut trips = app.trips.clone();
    trips.push(trip(
        6,
        "2026-06-14T15:00:00Z",
        Some(link(3, Direction::Return)),
    ));
    app.set_trips(trips);
    app.open_adventure(AdventureId(3));
    assert_eq!(app.attachment(), Some(link(3, Direction::Outbound)));
    assert_eq!(app.form.line.text(), "Example Village 14.6. at 7");
}

#[test]
fn gt_without_a_transport_fills_the_search_from_home_to_the_start_of_the_track() {
    let mut app = app();
    app.select_trip(TripId(2));
    gt(&mut app, AdventureId(3));
    assert!(app.on_search());
    assert_eq!(app.overlay, Some(Overlay::Search));
    assert_eq!(app.form.from.text(), "Ashford");
    assert_eq!(app.form.focus, Field::To);
    assert_eq!(app.start().unwrap().unwrap().text, "Ashford");
    assert_eq!(app.form.line.text(), "Example Village 14.6. at 7");
    let search = search_of(app.search_key(&key(KeyCode::Enter)));
    assert_eq!(search.attachment, Some(link(3, Direction::Outbound)));
    assert_eq!(search.query.from.latitude, 51.34);
    assert_eq!(search.query.to.latitude, 50.0);
    assert_eq!(search.query.time, at("2026-06-14T07:00:00Z"));
}

#[test]
fn a_changed_track_field_links_nothing_and_a_changed_home_keeps_the_link() {
    let mut app = app();
    app.open_adventure(AdventureId(3));
    app.places[0].starred = true;
    // The filled start keeps its name. An empty start is the new home.
    assert_eq!(app.start().unwrap().unwrap().text, "Ashford");
    app.form.from = TextField::default();
    assert_eq!(app.start().unwrap().unwrap().text, "Brookmere");
    assert_eq!(app.attachment(), Some(link(3, Direction::Outbound)));
    app.form.line = TextField::from("Example   Village tomorrow");
    assert_eq!(app.attachment(), Some(link(3, Direction::Outbound)));
    app.form.line = TextField::from("Fernhill 14.6. at 7");
    assert_eq!(app.attachment(), None);
    app.form.line = TextField::from("Example Village 31.2.");
    assert_eq!(app.attachment(), None);
    app.form.target = None;
    assert_eq!(app.attachment(), None);
}

#[test]
fn gt_without_home_fills_the_track_and_enter_tells_the_user_to_star_a_place() {
    let mut app = app();
    app.places = vec![brookmere()];
    gt(&mut app, AdventureId(3));
    assert_eq!(app.form.line.text(), "Example Village 14.6. at 7");
    assert_eq!(app.search_key(&key(KeyCode::Enter)), None);
    let error = app.status.error.clone().unwrap();
    assert!(error.contains("star a place in the Weather tab"), "{error}");
    assert!(app.fill_search(AdventureId(3), Direction::Return).is_some());
    assert_eq!(app.form.line.text(), "15.6. by 18");
    assert!(app.fill_search(AdventureId(9), Direction::Return).is_none());
}

#[test]
fn tab_reaches_the_start_of_a_return_trip_and_an_empty_start_is_home() {
    let mut app = app();
    assert!(app.fill_search(AdventureId(3), Direction::Return).is_some());
    app.lookup = None;
    assert_eq!(app.form.from.text(), "Example Village");
    assert_eq!(app.form.line.text(), "Ashford 15.6. by 18");
    assert_eq!(app.attachment(), Some(link(3, Direction::Return)));
    app.search_key(&key(KeyCode::Tab));
    assert_eq!(app.form.focus, Field::From);
    type_in(&mut app, "");
    assert_eq!(app.form.line.text(), "Ashford 15.6. by 18");
    assert_eq!(app.start().unwrap().unwrap().text, "Ashford");
    assert_eq!(app.attachment(), None);
    app.search_key(&key(KeyCode::BackTab));
    assert_eq!(app.form.focus, Field::To);
    type_in(&mut app, "Brookmere tomorrow");
    let search = search_of(app.search_key(&key(KeyCode::Enter)));
    assert_eq!(search.origin, "Ashford");
    assert_eq!(search.attachment, None);
}

#[test]
fn gt_on_an_adventure_without_a_track_says_so_and_a_gone_adventure_is_an_error() {
    let mut app = app();
    app.select_trip(TripId(3));
    app.open_adventure(AdventureId(2));
    assert!(app.on_search());
    assert_eq!(app.overlay, None);
    assert!(app.status.error.as_ref().unwrap().contains("no track"));
    app.open_adventure(AdventureId(9));
    assert_eq!(app.status.error.as_deref(), Some("The adventure is gone."));
}

#[test]
fn gt_keeps_an_open_question_and_says_how_to_go_on() {
    let mut app = app();
    app.select_trip(TripId(3));
    app.apply(crate::tui::transport::keys::Action::Remove);
    app.open_adventure(AdventureId(1));
    assert_eq!(app.mode(), Mode::Confirm);
    assert_eq!(app.selected_trip().unwrap().id, TripId(3));
    assert!(app.status.text.contains("Esc closes the open dialog"));
}

/// The app after `gt` on Valley Walk, with results of its search and a second search running.
fn linked_to_valley() -> App {
    let mut app = app();
    gt(&mut app, AdventureId(3));
    let search = search_of(app.search_key(&key(KeyCode::Enter)));
    app.searching = Some(search.clone());
    app.found(
        search.clone(),
        Ok(vec![found("2026-06-14T05:12:00Z", "2026-06-14T07:00:00Z")]),
    );
    app.searching = Some(search);
    app
}

#[test]
fn a_gone_adventure_drops_the_link_of_the_search_the_results_and_the_running_search() {
    let mut app = linked_to_valley();
    let mut adventures = app.adventures.clone();
    app.set_adventures(adventures.clone());
    assert!(app.form.target.is_some());
    assert!(app.unlinked.is_empty());
    adventures.retain(|adventure| adventure.id != AdventureId(3));
    app.set_adventures(adventures);
    assert_eq!(app.form.target, None);
    assert_eq!(app.results.as_ref().unwrap().search.attachment, None);
    assert_eq!(app.unlinked, [AdventureId(3)]);
    let (_, attachment) = match app.apply(crate::tui::transport::keys::Action::Save) {
        Some(Command::Save(draft, attachment)) => (draft, attachment),
        other => panic!("no save: {other:?}"),
    };
    assert_eq!(attachment, None);
    // The running search ends without its link.
    let search = app.searching.clone().unwrap();
    app.found(
        search,
        Ok(vec![found("2026-06-14T06:12:00Z", "2026-06-14T08:00:00Z")]),
    );
    assert_eq!(app.results.as_ref().unwrap().search.attachment, None);
    assert!(app.unlinked.is_empty());
}

#[test]
fn a_removed_adventure_whose_id_comes_back_links_nothing() {
    let mut app = linked_to_valley();
    app.forget_adventure(AdventureId(1));
    assert!(app.form.target.is_some());
    app.forget_adventure(AdventureId(3));
    app.forget_adventure(AdventureId(3));
    // The adventures still hold id 3, as a new adventure with the reused id would.
    app.set_adventures(app.adventures.clone());
    assert_eq!(app.form.target, None);
    assert_eq!(app.results.as_ref().unwrap().search.attachment, None);
    assert_eq!(app.unlinked, [AdventureId(3)]);
}

#[test]
fn gt_puts_the_track_end_on_a_stop_and_keeps_the_link() {
    let mut app = app();
    let Some(Command::FindStops { query, at }) = app.open_adventure(AdventureId(3)) else {
        panic!("no stop search");
    };
    assert_eq!(at.latitude, 50.0);
    assert!(app.lookup.as_ref().unwrap().stops);
    // One stop replaces the place in the line and keeps the time, and the search waits.
    let one = vec![hit("Example Village Station", 50.01)];
    assert_eq!(app.places_found(&query, Ok(one)), None);
    assert_eq!(app.form.line.text(), "Example Village Station 14.6. at 7");
    assert_eq!(app.overlay, Some(Overlay::Search));
    assert_eq!(app.attachment(), Some(link(3, Direction::Outbound)));
    // Several stops open the picker, and Enter takes one without a search.
    let Some(Command::FindStops { query, .. }) =
        app.fill_search(AdventureId(3), Direction::Outbound)
    else {
        panic!("no stop search");
    };
    let two = vec![
        hit("Example Village Station", 50.01),
        hit("Example Village Quay", 50.02),
    ];
    assert_eq!(app.places_found(&query, Ok(two)), None);
    assert!(app.place_picker().unwrap().stops);
    assert_eq!(app.place_picker_key(&key(KeyCode::Down)), None);
    assert_eq!(app.place_picker_key(&key(KeyCode::Enter)), None);
    assert_eq!(app.form.line.text(), "Example Village Quay 14.6. at 7");
    assert_eq!(app.attachment(), Some(link(3, Direction::Outbound)));
    assert_eq!(app.overlay, Some(Overlay::Search));
    let search = search_of(app.search_key(&key(KeyCode::Enter)));
    assert_eq!(search.query.to.latitude, 50.02);
    // The stop of a return trip becomes the start.
    let Some(Command::FindStops { query, .. }) = app.fill_search(AdventureId(3), Direction::Return)
    else {
        panic!("no stop search");
    };
    let one = vec![hit("Example Village Station", 50.01)];
    assert_eq!(app.places_found(&query, Ok(one)), None);
    assert_eq!(
        app.start().unwrap().unwrap().text,
        "Example Village Station"
    );
    assert_eq!(app.form.line.text(), "Ashford 15.6. by 18");
    assert_eq!(app.attachment(), Some(link(3, Direction::Return)));
}

#[test]
fn esc_cancels_a_stop_search_before_its_answer() {
    let mut app = app();
    let Some(Command::FindStops { query, .. }) = app.open_adventure(AdventureId(3)) else {
        panic!("no stop search");
    };
    assert_eq!(app.search_key(&key(KeyCode::Esc)), None);
    let two = vec![
        hit("Example Village Station", 50.01),
        hit("Example Village Quay", 50.02),
    ];
    assert_eq!(app.places_found(&query, Ok(two)), None);
    assert_eq!(app.overlay, None);
    assert!(app.place_picker().is_none());
    assert!(app.ready.is_none());
    assert_eq!(app.form.line.text(), "Example Village 14.6. at 7");
    let point = app.destination_point("Example Village").unwrap().unwrap();
    assert_eq!(point.latitude, 50.0);
}

#[test]
fn a_failed_or_empty_stop_search_keeps_the_point_of_the_track() {
    let mut app = app();
    let Some(Command::FindStops { query, .. }) = app.open_adventure(AdventureId(3)) else {
        panic!("no stop search");
    };
    assert_eq!(app.places_found(&query, Err("offline".to_owned())), None);
    assert!(app.status.error.as_ref().unwrap().contains("offline"));
    assert_eq!(app.form.line.text(), "Example Village 14.6. at 7");
    assert_eq!(app.lookup, None);
    gt(&mut app, AdventureId(3));
    assert!(app.status.text.contains("No stop near the track"));
    let point = app.destination_point("Example Village").unwrap().unwrap();
    assert_eq!(point.latitude, 50.0);
}

#[test]
fn a_track_name_with_a_date_does_not_read_back_and_an_error_says_so() {
    let mut app = app();
    let mut adventures = app.adventures.clone();
    for adventure in &mut adventures {
        if adventure.id == AdventureId(3) {
            adventure.region = Some("Harz 18.05.2026".to_owned());
        }
    }
    app.set_adventures(adventures);
    gt(&mut app, AdventureId(3));
    assert_eq!(app.form.line.text(), "Harz 18.05.2026 14.6. at 7");
    let error = app.status.error.clone().unwrap();
    assert!(
        error.contains("\"Harz 18.05.2026\" holds a date or a time"),
        "{error}"
    );
    let reading = app.reading().unwrap_err();
    assert!(reading.contains("is a second date"), "{reading}");
    assert_eq!(app.attachment(), None);
    // A name without a date fills the line without the error.
    app.status.error = None;
    gt(&mut app, AdventureId(1));
    assert_eq!(app.status.error, None);
}
