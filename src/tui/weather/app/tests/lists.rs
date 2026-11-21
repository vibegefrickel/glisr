//! The order of the places, the filter and the selection.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::*;

fn titles(app: &App) -> Vec<String> {
    (0..app.order.len())
        .map(|index| app.place_at(index).unwrap().title())
        .collect()
}

fn type_text(app: &mut App, text: &str) {
    for character in text.chars() {
        app.filter_key(KeyEvent::new(KeyCode::Char(character), KeyModifiers::NONE));
    }
}

fn key(app: &mut App, code: KeyCode) {
    app.filter_key(KeyEvent::new(code, KeyModifiers::NONE));
}

#[test]
fn the_starred_places_come_first_and_each_group_keeps_the_file_order() {
    let app = App::new(places(), Layout::Maximal);
    assert_eq!(
        titles(&app),
        [
            "Leipzig, Saxony",
            "Talheim, Example Region",
            "Bergdorf, Hills",
            "53.5507, 9.9930"
        ]
    );
    assert_eq!(app.starred, 1);
    assert_eq!(app.selected_place().unwrap().title(), "Leipzig, Saxony");
}

#[test]
fn a_place_without_a_forecast_has_none() {
    let mut app = App::new(places(), Layout::Maximal);
    assert!(app.selected_forecast().is_none());
    let id = app.selected_place().unwrap().id();
    app.merge_forecasts(vec![(id, forecast(2))]);
    assert_eq!(app.selected_forecast().unwrap().days.len(), 2);
}

#[test]
fn the_filter_matches_the_title_and_the_country_without_case() {
    let mut app = App::new(places(), Layout::Maximal);
    app.apply(Action::Filter);
    assert!(app.filtering());
    type_text(&mut app, "HILL");
    assert_eq!(titles(&app), ["Bergdorf, Hills"]);
    assert_eq!(app.starred, 0);
    app.set_filter("germ");
    assert_eq!(
        app.order.len(),
        3,
        "the place by coordinates has no country"
    );
    app.set_filter("9.99");
    assert_eq!(titles(&app), ["53.5507, 9.9930"]);
}

#[test]
fn enter_keeps_the_filter_and_esc_clears_it() {
    let mut app = App::new(places(), Layout::Maximal);
    app.place_cursor = 2;
    app.apply(Action::Filter);
    type_text(&mut app, "ta");
    assert_eq!(
        app.place_cursor, 0,
        "a new filter starts at the first match"
    );
    key(&mut app, KeyCode::Enter);
    assert!(!app.filtering());
    assert_eq!(app.status.text, "filter: ta · Esc clears");
    assert_eq!(titles(&app), ["Talheim, Example Region"]);
    // Esc in the place pane clears a kept filter before it quits.
    assert_eq!(app.apply(Action::Back), None);
    assert_eq!(app.order.len(), 4);
    assert_eq!(app.apply(Action::Back), Some(Command::Quit));
    app.apply(Action::Filter);
    type_text(&mut app, "x");
    key(&mut app, KeyCode::Esc);
    assert!(!app.filtering());
    assert_eq!(app.order.len(), 4);
}

#[test]
fn the_filter_edits_its_text_and_ignores_the_keys_of_a_draft() {
    let mut app = App::new(places(), Layout::Maximal);
    app.apply(Action::Filter);
    type_text(&mut app, "tax");
    key(&mut app, KeyCode::Backspace);
    assert_eq!(app.filter.text(), "ta");
    key(&mut app, KeyCode::Up);
    app.filter_key(KeyEvent::new(KeyCode::Char('l'), KeyModifiers::ALT));
    assert_eq!(app.filter.text(), "tal");
    assert!(app.filtering());
}

#[test]
fn ctrl_u_clears_the_whole_filter_and_the_list_shows_all_places_again() {
    let mut app = App::new(places(), Layout::Maximal);
    app.apply(Action::Filter);
    type_text(&mut app, "tax");
    app.filter_key(KeyEvent::new(KeyCode::Left, KeyModifiers::NONE));
    app.filter_key(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::CONTROL));
    assert!(app.filter.is_empty());
    assert_eq!(app.order.len(), 4);
    assert!(app.filtering());
}

#[test]
fn the_filter_from_the_weather_pane_moves_to_the_places() {
    let mut app = App::new(places(), Layout::Maximal);
    app.pane = Pane::Weather;
    app.apply(Action::Filter);
    assert_eq!(app.pane, Pane::Places);
    assert_eq!(app.mode(), Mode::Filter);
}

#[test]
fn a_change_keeps_the_selected_place() {
    let mut app = App::new(places(), Layout::Maximal);
    app.select_place(2);
    assert_eq!(app.selected_place().unwrap().title(), "Bergdorf, Hills");
    app.keep_selection(|app| app.places[2].starred = true);
    assert_eq!(app.starred, 2);
    assert_eq!(app.place_cursor, 1, "Bergdorf moves up into the starred");
    assert_eq!(app.selected_place().unwrap().title(), "Bergdorf, Hills");
    app.keep_selection(|app| {
        app.places
            .retain(|place| place.name.as_deref() != Some("Bergdorf"));
    });
    assert_eq!(app.place_cursor, 1, "the cursor stays in range");
    app.keep_selection(|app| app.places.clear());
    assert_eq!(app.place_cursor, 0);
    assert!(app.selected_place().is_none());
}
