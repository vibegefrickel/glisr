//! The add dialog: a place by its coordinates, the search and its results, and the lookup of
//! the closest name.

use super::*;
use crate::geo::{reverse::ClosestName, search::Hit};

fn hit(name: &str, latitude: f64, longitude: f64) -> Hit {
    Hit {
        name: name.to_owned(),
        region: Some("Example Region".to_owned()),
        country: Some("Germany".to_owned()),
        country_code: None,
        latitude,
        longitude,
        timezone: None,
    }
}

#[test]
fn a_comma_pair_adds_the_place_by_its_coordinates() {
    let mut app = app();
    assert_eq!(app.apply(Action::Add), None);
    assert_eq!(app.mode(), Mode::Add);
    type_in(&mut app, " 49.5, 9.5 ");
    let command = press(&mut app, KeyCode::Enter);
    let id = app.places[4].id();
    assert_eq!(command, Some(Command::Added { id, lookup: true }));
    assert_eq!(app.mode(), Mode::Normal);
    assert_eq!(app.places.len(), 5);
    assert_eq!(app.selected_place().unwrap().title(), "49.5000, 9.5000");
    assert_eq!(app.status.text, "added 49.5000, 9.5000");
    assert!(app.search.is_none());
}

#[test]
fn a_comma_pair_out_of_range_shows_the_range_and_searches_nothing() {
    let mut app = app();
    app.apply(Action::Add);
    type_in(&mut app, "91, 12");
    assert_eq!(press(&mut app, KeyCode::Enter), None);
    assert_eq!(app.mode(), Mode::Normal);
    assert_eq!(app.places.len(), 4);
    let error = app.status.error.clone().unwrap();
    assert!(error.contains("latitude must be from -90 to 90"), "{error}");
}

#[test]
fn a_new_place_is_selected_even_when_a_filter_hides_it() {
    let mut app = app();
    app.set_filter("leip");
    app.pane = Pane::Weather;
    app.apply(Action::Add);
    type_in(&mut app, "49.5, 9.5");
    press(&mut app, KeyCode::Enter);
    assert!(app.filter.is_empty());
    assert_eq!(app.selected_place().unwrap().title(), "49.5000, 9.5000");
    assert_eq!(app.pane, Pane::Places);
}

#[test]
fn a_place_in_the_list_is_an_error() {
    let mut app = app();
    app.apply(Action::Add);
    type_in(&mut app, "51.3396, 12.3713");
    assert_eq!(press(&mut app, KeyCode::Enter), None);
    assert_eq!(app.places.len(), 4);
    assert_eq!(
        app.status.error.as_deref(),
        Some("51.3396, 12.3713 is in the list already.")
    );
    assert_eq!(app.mode(), Mode::Normal);
}

#[test]
fn an_empty_text_stays_in_the_dialog_and_esc_closes_it() {
    let mut app = app();
    app.apply(Action::Add);
    assert_eq!(press(&mut app, KeyCode::Enter), None);
    assert_eq!(app.mode(), Mode::Add);
    type_in(&mut app, "abc");
    assert_eq!(app.input.text(), "abc");
    press(&mut app, KeyCode::Esc);
    assert_eq!(app.mode(), Mode::Normal);
    app.apply(Action::Add);
    assert!(app.input.is_empty());
}

#[test]
fn other_text_starts_the_search_and_the_results_take_the_keys() {
    let mut app = app();
    app.apply(Action::Add);
    type_in(&mut app, "Talheim");
    assert_eq!(
        press(&mut app, KeyCode::Enter),
        Some(Command::Search("Talheim".to_owned()))
    );
    // The search runs: Enter does nothing yet.
    assert_eq!(press(&mut app, KeyCode::Enter), None);
    assert_eq!(app.mode(), Mode::Add);
    assert!(app.search_finished(
        "Talheim",
        Ok(vec![
            hit("Talheim", 48.771, 9.882),
            hit("Talheim", 48.1, 8.2)
        ])
    ));
    assert_eq!(app.search.as_ref().unwrap().hits.as_ref().unwrap().len(), 2);
    press(&mut app, KeyCode::Char('j'));
    press(&mut app, KeyCode::Down);
    assert_eq!(app.search.as_ref().unwrap().cursor, 1);
    press(&mut app, KeyCode::Char('x'));
    press(&mut app, KeyCode::Char('k'));
    press(&mut app, KeyCode::Up);
    assert_eq!(app.search.as_ref().unwrap().cursor, 0);
    press(&mut app, KeyCode::Char('j'));
    let command = press(&mut app, KeyCode::Enter);
    let id = app.places[4].id();
    assert_eq!(command, Some(Command::Added { id, lookup: false }));
    let added = app.selected_place().unwrap();
    assert_eq!(added.title(), "Talheim, Example Region");
    assert_eq!((added.latitude, added.longitude), (48.1, 8.2));
    assert_eq!(added.country.as_deref(), Some("Germany"));
    assert!(app.search.is_none());
    assert_eq!(app.mode(), Mode::Normal);
}

#[test]
fn esc_cancels_the_results() {
    let mut app = app();
    app.apply(Action::Add);
    type_in(&mut app, "Talheim");
    press(&mut app, KeyCode::Enter);
    app.search_finished("Talheim", Ok(vec![hit("Talheim", 48.771, 9.882)]));
    assert_eq!(press(&mut app, KeyCode::Esc), None);
    assert!(app.search.is_none());
    assert_eq!(app.mode(), Mode::Normal);
    assert_eq!(app.places.len(), 4);
}

#[test]
fn an_answer_for_an_old_text_changes_nothing() {
    let mut app = app();
    assert!(!app.search_finished("Talheim", Ok(vec![hit("Talheim", 1.0, 2.0)])));
    app.apply(Action::Add);
    type_in(&mut app, "Talheim");
    press(&mut app, KeyCode::Enter);
    assert!(!app.search_finished("Bergdorf", Ok(vec![hit("Bergdorf", 1.0, 2.0)])));
    assert!(app.search.as_ref().unwrap().hits.is_none());
}

#[test]
fn a_search_without_hits_or_with_an_error_closes_the_dialog() {
    let mut app = app();
    app.apply(Action::Add);
    type_in(&mut app, "Xyzzy");
    press(&mut app, KeyCode::Enter);
    assert!(app.search_finished("Xyzzy", Ok(Vec::new())));
    assert_eq!(
        app.status.text,
        "No place found for Xyzzy. Try another name."
    );
    assert_eq!(app.mode(), Mode::Normal);
    app.apply(Action::Add);
    type_in(&mut app, "Talheim");
    press(&mut app, KeyCode::Enter);
    assert!(app.search_finished("Talheim", Err("timeout".to_owned())));
    assert_eq!(
        app.status.error.as_deref(),
        Some("Open-Meteo did not answer: timeout")
    );
    assert!(app.search.is_none());
}

#[test]
fn the_closest_name_fills_a_place_without_a_name() {
    let mut app = app();
    let id = app.places[3].id();
    let closest = ClosestName {
        name: "Dorf".to_owned(),
        region: Some("Region".to_owned()),
        country: Some("Austria".to_owned()),
    };
    assert_eq!(app.name_found(&id, Ok(closest)), Some(Command::Save));
    assert_eq!(app.places[3].title(), "Dorf, Region");
    assert_eq!(app.places[3].country.as_deref(), Some("Austria"));
}

#[test]
fn a_failed_lookup_keeps_the_coordinates_and_says_so() {
    let mut app = app();
    let id = app.places[3].id();
    assert_eq!(app.name_found(&id, Err("timeout".to_owned())), None);
    assert_eq!(app.places[3].name, None);
    assert_eq!(
        app.status.text,
        "No name for 53.5507, 9.9930: timeout. The title is the coordinates."
    );
}

#[test]
fn a_lookup_does_not_replace_a_name_and_ignores_a_removed_place() {
    let mut app = app();
    let leipzig = app.places[1].id();
    let closest = ClosestName {
        name: "Other".to_owned(),
        region: None,
        country: None,
    };
    assert_eq!(app.name_found(&leipzig, Ok(closest.clone())), None);
    assert_eq!(app.places[1].name.as_deref(), Some("Leipzig, Saxony"));
    let gone = place("Gone", None, 1.0, 2.0).id();
    assert_eq!(app.name_found(&gone, Ok(closest)), None);
}
