//! `f` with its prompts: the time, the home place and the search that it builds.

use super::*;
use crate::{model::Coordinate, transit::Query};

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
    store_trip(&mut app, ridge_trip(Direction::Return));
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

#[test]
fn the_return_prompt_starts_at_15_00_without_a_stored_trip() {
    let mut app = bare_app();
    app.places = vec![home()];
    app.set_trips(vec![ridge_trip(Direction::Outbound)]);
    app.select_adventure(AdventureId(1));
    app.apply(Action::NextBox);
    app.apply(Action::Search);
    let Some(Overlay::Prompt(prompt)) = &app.overlay else {
        panic!("no prompt");
    };
    assert_eq!(prompt.field.text(), "d 15:00");
}

#[test]
fn a_blank_region_gives_the_name_of_the_adventure_as_the_destination() {
    let mut app = on_ridge();
    for adventure in &mut app.adventures {
        adventure.region = Some("  ".to_owned());
    }
    let Some(Command::Search(search)) = search(&mut app, "d 7:30") else {
        panic!("no search");
    };
    assert_eq!(search.destination, "Ridge Trail");
}

#[test]
fn a_key_without_an_edit_leaves_the_prompt_and_its_text_as_they_are() {
    let mut app = on_ridge();
    app.apply(Action::Search);
    let before = app.overlay.clone();
    assert_eq!(app.dialog_key(&key(KeyCode::F(5))), None);
    assert_eq!(app.overlay, before);
}

#[test]
fn a_dialog_key_keeps_an_overlay_that_is_no_dialog() {
    let mut app = on_ridge();
    app.overlay = Some(Overlay::Help);
    assert_eq!(app.dialog_key(&key(KeyCode::Char('x'))), None);
    assert_eq!(app.overlay, Some(Overlay::Help));
}
