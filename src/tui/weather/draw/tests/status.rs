//! The status bar and the message row: the current weather, the right groups, the empty message
//! row in the mode `NORMAL`, the notice and the error.

use super::*;

#[test]
fn the_bar_shows_the_tabs_the_current_weather_the_place_the_range_and_the_clock() {
    let mut app = app_in(FrameLayout::Maximal);
    let terminal = drawn(&mut app, 170, 40);
    let bar = row_of(&terminal, 38);
    let tabs = format!(" NORMAL {}", crate::tui::tabs::group_text());
    for part in [
        tabs.as_str(),
        "\u{e318}  Slight rain",
        "+11°C",
        "feels like +8°C",
        "\u{e373}  78%",
        "↙ 15 km/h  ",
        "Leipzig  days 1–3 of 12  Thu 19 Nov 15:04 ",
    ] {
        assert!(bar.contains(part), "{part} in {bar}");
    }
    assert_eq!(cell(&terminal, 1, 38).fg, ratatui::style::Color::Red);
    assert!(
        !bar.contains("hPa") && !bar.contains('\u{e372}'),
        "no pressure: {bar}"
    );
    assert!(!bar.contains("gusts"), "the bar keeps its parts: {bar}");
}

#[test]
fn a_place_in_another_zone_shows_no_zone_time() {
    let mut app = app_in(FrameLayout::Maximal);
    let id = app.selected_place().unwrap().id();
    app.forecasts.get_mut(&id).unwrap().timezone = "Europe/Lisbon".to_owned();
    let terminal = drawn(&mut app, 170, 40);
    let bar = row_of(&terminal, 38);
    assert!(bar.contains("days 1–3 of 12  Thu 19 Nov 15:04 "), "{bar}");
}

#[test]
fn a_place_without_a_name_shows_its_coordinates_in_the_bar() {
    let mut app = app_in(FrameLayout::Maximal);
    app.apply(Action::Last);
    let terminal = drawn(&mut app, 170, 40);
    let bar = row_of(&terminal, 38);
    assert!(bar.contains("53.5507, 9.9930  days 1–3 of 12"), "{bar}");
}

#[test]
fn the_message_row_is_empty_in_the_mode_normal() {
    for (width, height) in SIZES {
        let mut app = app_in(FrameLayout::Maximal);
        let terminal = drawn(&mut app, width, height);
        let row = row_of(&terminal, height - 1);
        assert!(row.trim().is_empty(), "{width}x{height}: {row}");
        assert_eq!(app.mode(), Mode::Normal);
    }
}

#[test]
fn the_message_row_shows_the_filter_and_the_add_field() {
    let mut app = app_in(FrameLayout::Maximal);
    app.apply(Action::Filter);
    let terminal = drawn(&mut app, 120, 40);
    assert!(row_of(&terminal, 38).starts_with(" FILTER "));
    assert!(
        row_of(&terminal, 39).starts_with(" /"),
        "{}",
        row_of(&terminal, 39)
    );
    let mut app = app_in(FrameLayout::Maximal);
    app.apply(Action::Add);
    let terminal = drawn(&mut app, 120, 40);
    assert!(row_of(&terminal, 38).starts_with(" ADD "));
    assert!(
        row_of(&terminal, 39).starts_with(" add: "),
        "{}",
        row_of(&terminal, 39)
    );
}

#[test]
fn a_notice_and_an_error_show_in_the_message_row() {
    let mut app = app_in(FrameLayout::Maximal);
    app.status.text = "opened https://example.org".to_owned();
    let terminal = drawn(&mut app, 120, 40);
    assert!(row_of(&terminal, 39).starts_with(" opened https://example.org"));
    app.status.error = Some("Open-Meteo did not answer: timeout".to_owned());
    let terminal = drawn(&mut app, 120, 40);
    assert!(row_of(&terminal, 39).starts_with(" Open-Meteo did not answer: timeout"));
    assert_eq!(cell(&terminal, 1, 39).fg, frame::alert().fg.unwrap());
}

#[test]
fn without_a_forecast_the_bar_has_no_weather_and_no_range() {
    let mut app = App::new(
        crate::tui::weather::app::tests::places(),
        FrameLayout::Maximal,
    );
    let terminal = drawn(&mut app, 120, 40);
    let bar = row_of(&terminal, 38);
    assert!(!bar.contains("°C"), "{bar}");
    assert!(!bar.contains("days"), "{bar}");
    assert!(bar.contains("Leipzig  Thu 19 Nov 15:04 "), "{bar}");
}

#[test]
fn the_bar_shows_that_a_fetch_runs() {
    let mut app = app_in(FrameLayout::Maximal);
    let terminal = drawn(&mut app, 120, 40);
    assert!(!row_of(&terminal, 38).contains("fetching"));
    app.fetching = true;
    let terminal = drawn(&mut app, 120, 40);
    let bar = row_of(&terminal, 38);
    assert!(bar.contains("\u{F0E10}   fetching…"), "{bar}");
}
