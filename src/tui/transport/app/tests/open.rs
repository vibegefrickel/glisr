//! `gt` of the Routes tab and `R`: the search of the way there of an adventure without a
//! transport, the search of the way back, the selection of a transport with both ways, and the
//! link of a result.

use super::*;
use crate::tui::transport::keys::Action;

#[test]
fn gt_with_both_ways_selects_the_transport_of_the_adventure() {
    let mut app = app();
    app.overlay = Some(Overlay::Search);
    app.pane = Pane::Detail;
    app.open_adventure(AdventureId(1));
    assert_eq!(app.selected_transport().unwrap().id, TransportId(1));
    assert_eq!(app.pane, Pane::List);
    assert_eq!(app.overlay, None);
}

/// The app with a one-way transport 6 of Valley Walk on its start day.
fn valley_one_way() -> App {
    let mut app = app();
    let mut transports = app.transports.clone();
    transports.push(transport(6, "2026-06-14T05:00:00Z", Some(3)));
    app.set_transports(transports);
    app
}

#[test]
fn gt_with_a_way_there_fills_the_search_of_the_way_back_from_its_end() {
    let mut app = valley_one_way();
    assert_eq!(app.open_adventure(AdventureId(3)), None);
    assert_eq!(app.overlay, Some(Overlay::Search));
    assert!(app.on_search());
    assert_eq!(app.form.from.text(), "Stop 6");
    assert_eq!(app.form.focus, Field::To);
    assert_eq!(app.form.line.text(), "Ashford 15.6. by 18");
    assert_eq!(app.reading().as_deref(), Ok("Mon 15 Jun, arrives by 18:00"));
    assert_eq!(app.way(), Some(Way::Back(TransportId(6))));
    let search = search_of(app.search_key(&key(KeyCode::Enter)));
    assert_eq!(search.origin, "Stop 6");
    assert_eq!(search.destination, "Ashford");
    assert_eq!(search.way, Some(Way::Back(TransportId(6))));
    assert_eq!(search.query.from.latitude, 50.1);
    assert_eq!(search.query.to.latitude, 51.3);
    assert!(search.query.arrive_by);
    assert_eq!(search.query.time, at("2026-06-15T18:00:00Z"));
}

#[test]
fn both_ways_of_a_trip_in_parts_take_the_first_part_that_ends_today_or_later() {
    let mut app = valley_one_way();
    let day = |month, day| jiff::civil::date(2026, month, day);
    let valley = app
        .adventures
        .iter_mut()
        .find(|adventure| adventure.id == AdventureId(3))
        .unwrap();
    // Today is 10 May, so the first part is past and the second part counts.
    valley.parts = vec![
        (day(5, 2), day(5, 3)),
        (day(6, 14), day(6, 15)),
        (day(7, 4), day(7, 5)),
    ];
    (valley.start_date, valley.end_date) = (Some(day(5, 2)), Some(day(7, 5)));
    let parts = valley.parts.clone();
    app.open_adventure(AdventureId(3));
    assert_eq!(app.form.line.text(), "Ashford 15.6. by 18");

    let mut app = super::app();
    let valley = app
        .adventures
        .iter_mut()
        .find(|adventure| adventure.id == AdventureId(3))
        .unwrap();
    valley.parts = parts;
    (valley.start_date, valley.end_date) = (Some(day(5, 2)), Some(day(7, 5)));
    gt(&mut app, AdventureId(3));
    assert_eq!(app.form.line.text(), "Example Village 14.6. at 7");
}

#[test]
fn the_way_back_after_a_part_takes_the_part_of_the_way_there_not_the_next_part() {
    let mut app = valley_one_way();
    let day = |month, day| jiff::civil::date(2026, month, day);
    let valley = app
        .adventures
        .iter_mut()
        .find(|adventure| adventure.id == AdventureId(3))
        .unwrap();
    valley.parts = vec![(day(6, 14), day(6, 15)), (day(7, 4), day(7, 5))];
    (valley.start_date, valley.end_date) = (Some(day(6, 14)), Some(day(7, 5)));
    // Today is 16 June: the part of the way there of 14 June is over.
    app.clock = || at("2026-06-16T12:00:00Z");
    app.select_transport(TransportId(6));
    app.apply(Action::SearchBack);
    // The last day of that part is over, so the way back searches from today.
    assert_eq!(app.form.line.text(), "Ashford by 18");
}

#[test]
fn r_without_an_adventure_departs_at_the_first_full_hour_after_the_arrival() {
    let mut app = app();
    app.apply(Action::SearchBack);
    assert_eq!(app.overlay, None);
    assert!(app.status.text.contains("Select a saved transport first"));
    app.select_transport(TransportId(3));
    app.apply(Action::SearchBack);
    assert_eq!(app.overlay, Some(Overlay::Search));
    assert_eq!(app.form.from.text(), "Stop 3");
    // The way there arrives at 09:48.
    assert_eq!(app.form.line.text(), "Ashford 1.6. at 10");
    // Another start keeps the way back of the transport.
    app.search_key(&key(KeyCode::Tab));
    type_in(&mut app, "Brookmere");
    let search = search_of(app.search_key(&key(KeyCode::Enter)));
    assert_eq!(search.origin, "Brookmere");
    assert_eq!(search.query.from.latitude, 50.5);
    assert_eq!(search.way, Some(Way::Back(TransportId(3))));
    assert!(!search.query.arrive_by);
    assert_eq!(search.query.time, at("2026-06-01T10:00:00Z"));
    assert!(!app.search_back(TransportId(99), None));
}

#[test]
fn a_stop_without_a_point_asks_the_place_search() {
    let mut app = app();
    let mut transports = app.transports.clone();
    let mut alone = transport(6, "2026-06-14T05:00:00Z", None);
    alone.there.itinerary.legs[0].to.point = None;
    transports.push(alone);
    app.set_transports(transports);
    app.select_transport(TransportId(6));
    app.apply(Action::SearchBack);
    assert_eq!(
        app.search_key(&key(KeyCode::Enter)),
        Some(Command::FindPlace("Stop 6".to_owned()))
    );
}

#[test]
fn gt_without_a_transport_fills_the_search_from_home_to_the_start_of_the_track() {
    let mut app = app();
    app.select_transport(TransportId(3));
    gt(&mut app, AdventureId(3));
    assert!(app.on_search());
    assert_eq!(app.overlay, Some(Overlay::Search));
    assert_eq!(app.form.from.text(), "Ashford");
    assert_eq!(app.form.focus, Field::To);
    assert_eq!(app.start().unwrap().unwrap().text, "Ashford");
    assert_eq!(app.form.line.text(), "Example Village 14.6. at 7");
    let search = search_of(app.search_key(&key(KeyCode::Enter)));
    assert_eq!(search.way, Some(Way::There(AdventureId(3))));
    assert_eq!(search.query.from.latitude, 51.34);
    assert_eq!(search.query.to.latitude, 50.0);
    assert_eq!(search.query.time, at("2026-06-14T07:00:00Z"));
}

/// On the first day of the trip at 10:00, 07:00 is past: the search departs now.
#[test]
fn gt_on_the_first_day_of_the_trip_departs_now() {
    let mut app = app();
    app.clock = || at("2026-06-14T10:00:00Z");
    gt(&mut app, AdventureId(3));
    assert_eq!(app.form.line.text(), "Example Village");
    let search = search_of(app.search_key(&key(KeyCode::Enter)));
    assert_eq!(search.query.time, at("2026-06-14T10:00:00Z"));
}

#[test]
fn gt_on_a_past_trip_searches_from_today_and_a_day_before_today_sends_no_search() {
    let mut app = app();
    // The trip of 14 June is over on 20 June.
    app.clock = || at("2026-06-20T12:00:00Z");
    gt(&mut app, AdventureId(3));
    assert_eq!(app.form.line.text(), "Example Village at 7");
    let search = search_of(app.search_key(&key(KeyCode::Enter)));
    assert_eq!(search.query.time, at("2026-06-21T07:00:00Z"));
    // A date before today, typed by hand, shows the error and asks Transitous nothing.
    app.form.line = "Example Village 14.6.2026 at 7".into();
    assert_eq!(app.search_key(&key(KeyCode::Enter)), None);
    let error = app.status.error.clone().unwrap();
    assert!(
        error.contains("no connections for a day before today"),
        "{error}"
    );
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
    assert_eq!(app.way(), Some(Way::There(AdventureId(3))));
    app.form.line = TextField::from("Example   Village tomorrow");
    assert_eq!(app.way(), Some(Way::There(AdventureId(3))));
    app.form.line = TextField::from("Fernhill 14.6. at 7");
    assert_eq!(app.way(), None);
    app.form.line = TextField::from("Example Village 31.2.");
    assert_eq!(app.way(), None);
    app.form.target = None;
    assert_eq!(app.way(), None);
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
    assert!(app.fill_way_there(AdventureId(9)).is_none());
}

#[test]
fn gt_on_an_adventure_without_a_track_says_so_and_a_gone_adventure_is_an_error() {
    let mut app = app();
    app.select_transport(TransportId(3));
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
    app.select_transport(TransportId(3));
    app.apply(Action::Remove);
    app.open_adventure(AdventureId(1));
    assert_eq!(app.mode(), Mode::Confirm);
    assert_eq!(app.selected_transport().unwrap().id, TransportId(3));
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
        Ok(vec![found("2026-06-14T05:12:00Z", "2026-06-14T07:00:00Z")].into()),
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
    assert_eq!(app.results.as_ref().unwrap().search.way, None);
    assert_eq!(app.unlinked, [AdventureId(3)]);
    let (_, way) = match app.apply(Action::Save) {
        Some(Command::Save(draft, way, _)) => (draft, way),
        other => panic!("no save: {other:?}"),
    };
    assert_eq!(way, None);
    // The running search ends without its link.
    let search = app.searching.clone().unwrap();
    app.found(
        search,
        Ok(vec![found("2026-06-14T06:12:00Z", "2026-06-14T08:00:00Z")].into()),
    );
    assert_eq!(app.results.as_ref().unwrap().search.way, None);
    assert!(app.unlinked.is_empty());
}

#[test]
fn a_removed_adventure_whose_id_comes_back_links_nothing() {
    let mut app = linked_to_valley();
    app.forget_adventure(AdventureId(1));
    assert!(app.form.target.is_some());
    app.forget_adventure(AdventureId(3));
    app.forget_adventure(AdventureId(3));
    // The adventures still hold id 3, as a new adventure with the reused id does.
    app.set_adventures(app.adventures.clone());
    assert_eq!(app.form.target, None);
    assert_eq!(app.results.as_ref().unwrap().search.way, None);
    assert_eq!(app.unlinked, [AdventureId(3)]);
}

/// Another process removes the adventure, and a new one gets its id. Only the name shows it.
#[test]
fn a_new_name_under_the_linked_id_drops_the_link() {
    let mut app = linked_to_valley();
    let mut adventures = app.adventures.clone();
    for adventure in &mut adventures {
        if adventure.id == AdventureId(3) {
            adventure.name = "Other".to_owned();
        }
    }
    app.set_adventures(adventures);
    assert_eq!(app.form.target, None);
    assert_eq!(app.results.as_ref().unwrap().search.way, None);
    assert_eq!(app.unlinked, [AdventureId(3)]);
}

#[test]
fn gt_puts_the_track_start_on_a_stop_and_keeps_the_link() {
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
    assert_eq!(app.way(), Some(Way::There(AdventureId(3))));
    // Several stops open the picker, and Enter takes one without a search.
    let Some(Command::FindStops { query, .. }) = app.fill_way_there(AdventureId(3)) else {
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
    assert_eq!(app.way(), Some(Way::There(AdventureId(3))));
    assert_eq!(app.overlay, Some(Overlay::Search));
    let search = search_of(app.search_key(&key(KeyCode::Enter)));
    assert_eq!(search.query.to.latitude, 50.02);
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
    assert_eq!(app.way(), None);
    // A name without a date fills the line without the error.
    app.status.error = None;
    gt(&mut app, AdventureId(1));
    assert_eq!(app.status.error, None);
}

#[test]
fn gt_on_an_adventure_without_a_track_names_the_import() {
    let mut app = app();
    let id = app.adventures[0].id;
    app.adventures[0].tracks.clear();
    assert_eq!(app.fill_way_there(id), None);
    assert_eq!(
        app.status.error.as_deref(),
        Some("the adventure has no track: import one with :import in the Routes tab")
    );
}
