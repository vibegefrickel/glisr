//! `gw` of the Routes tab: the place of a start point, the add of a new place and the scroll to
//! the start day.

use jiff::civil::date;

use super::{app_with_forecasts, forecast, now, place};
use crate::{
    model::Place,
    tui::weather::app::{App, Command, Pane},
};

/// The id of the selected place.
fn selected(app: &App) -> String {
    app.selected_place().unwrap().id().to_string()
}

#[test]
fn a_known_start_point_selects_its_place_and_adds_nothing() {
    let mut app = app_with_forecasts();
    app.pane = Pane::Weather;
    let bergdorf = place("Bergdorf", Some("Hills"), 50.4289, 12.9541);
    // The coordinates of a track carry more decimals than the id.
    let start = Place::at(50.428_93, 12.954_07);
    assert_eq!(start.id(), bergdorf.id());
    let count = app.places.len();
    assert_eq!(app.open_place(&start, None, now()), None);
    assert_eq!(app.places.len(), count);
    assert_eq!(selected(&app), bergdorf.id().to_string());
    assert_eq!(app.pane, Pane::Places);
    assert_eq!(app.first_day, 0);
}

#[test]
fn a_new_start_point_joins_the_list_and_asks_for_the_store() {
    let mut app = app_with_forecasts();
    let mut start = Place::at(47.5, 11.25);
    start.name = Some("Example Valley".to_owned());
    let command = app.open_place(&start, None, now());
    assert_eq!(
        command,
        Some(Command::Added {
            id: start.id(),
            lookup: false,
        })
    );
    assert_eq!(selected(&app), start.id().to_string());
    assert_eq!(app.status.text, "added Example Valley");
    // A place without a name asks Nominatim for one.
    let unnamed = Place::at(46.0, 10.0);
    let Some(Command::Added { lookup, .. }) = app.open_place(&unnamed, None, now()) else {
        panic!("a new place");
    };
    assert!(lookup);
}

#[test]
fn a_filter_that_hides_the_place_clears() {
    let mut app = app_with_forecasts();
    app.set_filter("Leipzig");
    let talheim = place("Talheim", Some("Example Region"), 48.7710, 9.8820);
    app.open_place(&talheim, None, now());
    assert!(app.filter.is_empty());
    assert_eq!(selected(&app), talheim.id().to_string());
}

#[test]
fn the_start_day_in_the_forecast_scrolls_the_weather_pane() {
    let mut app = app_with_forecasts();
    let talheim = place("Talheim", Some("Example Region"), 48.7710, 9.8820);
    app.first_day = 3;
    app.open_place(&talheim, Some(date(2026, 11, 25)), now());
    assert_eq!(app.first_day, 6);
    assert_eq!(app.wanted_day, None);
    // A day outside the forecast shows the forecast from today.
    app.open_place(&talheim, Some(date(2027, 1, 5)), now());
    assert_eq!(app.first_day, 0);
    assert_eq!(app.wanted_day, None);
}

#[test]
fn a_new_place_waits_for_its_forecast_before_the_scroll() {
    let mut app = app_with_forecasts();
    let start = Place::at(47.5, 11.25);
    app.open_place(&start, Some(date(2026, 11, 22)), now());
    assert_eq!(app.first_day, 0);
    assert_eq!(app.wanted_day, Some((start.id(), date(2026, 11, 22))));
    // A forecast of another place changes nothing.
    app.scroll_to_wanted_day(now());
    assert!(app.wanted_day.is_some());
    app.merge_forecasts(vec![(start.id(), forecast(12))]);
    app.scroll_to_wanted_day(now());
    assert_eq!(app.first_day, 3);
    assert_eq!(app.wanted_day, None);
    // Another selected place ends the wait.
    app.open_place(&Place::at(46.0, 10.0), Some(date(2026, 11, 22)), now());
    app.select_place(0);
    app.scroll_to_wanted_day(now());
    assert_eq!(app.wanted_day, None);
    // Without a wait, the scroll does nothing.
    app.scroll_to_wanted_day(now());
    assert_eq!(app.wanted_day, None);
}
