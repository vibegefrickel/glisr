//! App tests: the shared helpers. Each topic has its own file. The draw, mouse and session tests
//! use the helpers too.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use jiff::{Span, Timestamp};

use super::*;
use crate::model::{Current, Day, Hour, with_region};

mod add;
mod edits;
mod lists;
mod navigation;
mod open;

/// The fetch time of every test forecast.
pub(crate) const FETCHED_AT: &str = "2026-11-19T14:00:00Z";
/// The time of every test draw: 4 minutes after the fetch, 15:04 in Berlin.
pub(crate) const NOW: &str = "2026-11-19T14:04:00Z";

pub(crate) fn now() -> Timestamp {
    NOW.parse().unwrap()
}

/// A place with a name and an optional region.
pub(crate) fn place(name: &str, region: Option<&str>, latitude: f64, longitude: f64) -> Place {
    Place {
        latitude,
        longitude,
        name: Some(with_region(name.to_owned(), region)),
        country: Some("Germany".to_owned()),
        starred: false,
    }
}

/// A starred place.
pub(crate) fn starred(name: &str, region: Option<&str>, latitude: f64, longitude: f64) -> Place {
    Place {
        starred: true,
        ..place(name, region, latitude, longitude)
    }
}

/// The places of most tests: one starred place, two other places and one place by coordinates.
pub(crate) fn places() -> Vec<Place> {
    vec![
        place("Talheim", Some("Example Region"), 48.7710, 9.8820),
        starred("Leipzig", Some("Saxony"), 51.3396, 12.3713),
        place("Bergdorf", Some("Hills"), 50.4289, 12.9541),
        Place {
            name: None,
            country: None,
            ..place("", None, 53.5507, 9.9930)
        },
    ]
}

/// A forecast of `days` days from 2026-11-19 in Berlin. Each day has its own weather code, and
/// the temperatures fall from day to day, so a test can tell the days apart.
pub(crate) fn forecast(days: usize) -> Forecast {
    let start = jiff::civil::date(2026, 11, 19);
    Forecast {
        timezone: "Europe/Berlin".to_owned(),
        utc_offset_seconds: 3600,
        elevation: 111.0,
        fetched_at: FETCHED_AT.parse().unwrap(),
        current: Current {
            time: start.at(15, 0, 0, 0),
            temperature: Some(11.2),
            felt_temperature: Some(8.0),
            humidity: Some(78),
            weather_code: Some(61),
            is_day: Some(true),
            wind_speed: Some(15.0),
            wind_direction: Some(45),
            wind_gusts: Some(40.0),
            cloud_cover: Some(90),
            snow_depth: None,
            freezing_level: Some(1400.0),
            precipitation: Some(0.4),
        },
        days: (0..days).map(|index| day(start, index)).collect(),
    }
}

/// The codes of the days in turn: rain, rain showers, overcast, clear sky.
const CODES: [u8; 4] = [61, 80, 3, 0];

fn day(start: Date, index: usize) -> Day {
    let date = start
        .checked_add(Span::new().days(i64::try_from(index).unwrap()))
        .unwrap();
    let offset = index as f64;
    let hours = (0..24)
        .map(|hour| Hour {
            time: date.at(hour, 0, 0, 0),
            temperature: 8.0 - offset + 3.0 * f64::from(hour.min(14)) / 14.0,
            precipitation: 0.1,
            precipitation_probability: Some(40),
            weather_code: CODES[index % CODES.len()],
            is_day: (8..17).contains(&hour),
            wind_speed: 20.0,
            wind_direction: 225,
            wind_gusts: Some(35.0),
            snowfall: Some(0.0),
        })
        .collect();
    Day {
        date,
        hours,
        weather_code: CODES[index % CODES.len()],
        temperature_max: 11.0 - offset,
        temperature_min: 8.0 - offset,
        precipitation_sum: 3.6,
        precipitation_probability_max: Some(82),
        wind_speed_max: 23.0,
        wind_direction_dominant: 45,
        wind_gusts_max: Some(45.0),
        snowfall_sum: Some(0.0),
        uv_index_max: Some(2.0),
        sunshine_duration: Some(22_320.0),
        sunrise: None,
        sunset: None,
    }
}

/// The app with `places()` and no forecast, for the edit and the add tests.
fn app() -> App {
    App::new(places(), Layout::Maximal)
}

/// Sends `code` to the open dialog.
fn press(app: &mut App, code: KeyCode) -> Option<Command> {
    app.dialog_key(KeyEvent::new(code, KeyModifiers::NONE))
}

/// Types `text` into the open dialog, one key for each character.
fn type_in(app: &mut App, text: &str) {
    for character in text.chars() {
        press(app, KeyCode::Char(character));
    }
}

/// An app with `places()` and a forecast of 12 days for each place.
pub(crate) fn app_with_forecasts() -> App {
    let mut app = App::new(places(), Layout::Maximal);
    let forecasts = app
        .places
        .iter()
        .map(|place| (place.id(), forecast(12)))
        .collect();
    app.merge_forecasts(forecasts);
    app
}
