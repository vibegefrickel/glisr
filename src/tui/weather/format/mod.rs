//! The texts of the screen: temperatures, coordinates, the wind, the age of a forecast, the
//! times of a place and the glyph slot. Pure functions, so the tests compare plain text.

use jiff::{
    SignedDuration, Timestamp,
    civil::Date,
    tz::{Offset, TimeZone},
};
use tuilibr::{
    cells,
    time::{self, AgeStyle},
};

use crate::{
    chart::axis::wind_arrow,
    meteo::codes::{Condition, condition},
    model::{Current, Day, Dropped, Forecast},
};

/// The glyph and the empty cell of its slot, so no text starts in the cell after the glyph.
pub(crate) fn slot(glyph: char) -> String {
    format!("{glyph} ")
}

/// The glyph slot and a text after one more space: `<glyph>  Light rain`.
pub(crate) fn with_glyph(glyph: char, text: &str) -> String {
    format!("{} {text}", slot(glyph))
}

/// A whole degree with its sign, as the list shows it: `+11°`, `0°`, `-4°`.
pub(crate) fn temperature(celsius: f64) -> String {
    let rounded = round(celsius);
    if rounded > 0 {
        format!("+{rounded}°")
    } else {
        format!("{rounded}°")
    }
}

/// The temperature of the current weather with its unit, `+11°C`, or `None` without a value.
pub(crate) fn current_temperature(celsius: Option<f64>) -> Option<String> {
    celsius.map(|celsius| format!("{}C", temperature(celsius)))
}

/// The wind of the current weather as a range up to the gusts. Without the speed or the
/// direction, the result is `None`.
pub(crate) fn current_wind(current: &Current, with_gusts: bool) -> Option<String> {
    let (speed, from) = current.wind_speed.zip(current.wind_direction)?;
    Some(if with_gusts {
        wind_with_gusts(speed, from, current.wind_gusts)
    } else {
        wind(speed, from)
    })
}

/// The condition and the daylight of the current weather, for the picture. A missing code gives
/// the unknown condition, and a missing daylight flag gives the day.
pub(crate) fn current_condition(current: &Current) -> (Condition, bool) {
    let code = current.weather_code.unwrap_or(u8::MAX);
    (condition(code), current.is_day.unwrap_or(true))
}

/// A rain amount of the bar scale: whole millimetres without decimals, `4 mm`, `0.5 mm`.
pub(crate) fn millimetres(amount: f64) -> String {
    if amount.fract().abs() < f64::EPSILON {
        format!("{amount:.0} mm")
    } else {
        format!("{amount:.1} mm")
    }
}

/// A whole degree without a sign for a positive value, as a maximum or a minimum: `11`, `-4`.
pub(crate) fn degrees(celsius: f64) -> String {
    round(celsius).to_string()
}

/// Rounds to a whole number. Adding 0 turns a negative zero into zero.
fn round(value: f64) -> i64 {
    cells::trunc_to_i64(value.round() + 0.0)
}

/// The coordinates with `decimals` places: `51.3396, 12.3713`.
pub(crate) fn coordinates(latitude: f64, longitude: f64, decimals: usize) -> String {
    format!("{latitude:.decimals$}, {longitude:.decimals$}")
}

/// The coordinates with their hemispheres, for the header: `51.34°N 12.37°E`.
pub(crate) fn hemispheres(latitude: f64, longitude: f64) -> String {
    let north = if latitude < 0.0 { 'S' } else { 'N' };
    let east = if longitude < 0.0 { 'W' } else { 'E' };
    format!(
        "{:.2}°{north} {:.2}°{east}",
        latitude.abs(),
        longitude.abs()
    )
}

/// The wind with its arrow: `↙ 15 km/h`.
pub(crate) fn wind(speed: f64, from: u16) -> String {
    format!("{} {} km/h", wind_arrow(from), round(speed))
}

/// The maximum and the minimum of a day, for the place list: `▲11 ▼9`.
pub(crate) fn day_temperatures(day: &Day) -> String {
    format!(
        "▲{} ▼{}",
        degrees(day.temperature_max),
        degrees(day.temperature_min)
    )
}

/// The rain sum of a day, for the place list, with its highest probability only when it rains:
/// `3.6mm 82%`, `0.0mm`.
pub(crate) fn day_rain(day: &Day) -> String {
    rain(day, "mm")
}

/// The rain sum of a day for the header, with a space before the unit: `3.6 mm 82%`, `0.0 mm`.
pub(crate) fn header_rain(day: &Day) -> String {
    rain(day, " mm")
}

/// The rain sum with `unit`, and the highest probability from 0.1 mm.
fn rain(day: &Day, unit: &str) -> String {
    let sum = format!("{:.1}", day.precipitation_sum);
    match day.precipitation_probability_max {
        Some(probability) if sum != "0.0" => format!("{sum}{unit} {probability}%"),
        _ => format!("{sum}{unit}"),
    }
}

/// The wind with its arrow as a range up to the gusts: `↙ 15—40 km/h`. Without gusts, or with
/// gusts that round to the wind or less: `↙ 15 km/h`.
pub(crate) fn wind_with_gusts(speed: f64, from: u16, gusts: Option<f64>) -> String {
    wind_range(wind_arrow(from), speed, gusts)
}

/// The short wind of a day heading: `↙ 23—45 km/h`, or `↙ 23 km/h` without a higher gust.
pub(crate) fn day_wind(day: &Day) -> String {
    let arrow = wind_arrow(day.wind_direction_dominant);
    wind_range(arrow, day.wind_speed_max, day.wind_gusts_max)
}

/// The arrow, the rounded speed and the rounded gusts with one unit, when the gusts are higher.
fn wind_range(arrow: impl std::fmt::Display, speed: f64, gusts: Option<f64>) -> String {
    let speed = round(speed);
    match gusts.map(round) {
        Some(gusts) if gusts > speed => format!("{arrow} {speed}—{gusts} km/h"),
        _ => format!("{arrow} {speed} km/h"),
    }
}

/// The highest UV index of a day as a whole number: `UV 5`.
pub(crate) fn uv_index(index: f64) -> String {
    format!("UV {}", round(index))
}

/// The sunshine of a day in hours with one decimal: `6.2 h sun`. Open-Meteo sends seconds.
pub(crate) fn sunshine(seconds: f64) -> String {
    format!("{:.1} h sun", seconds / 3600.0)
}

/// A snow amount shows from 0.1 cm, the first value with one decimal.
pub(crate) fn has_snow(centimetres: f64) -> bool {
    centimetres >= 0.05
}

/// The new snow of a day: `2.6 cm snow`.
pub(crate) fn snowfall(centimetres: f64) -> String {
    format!("{centimetres:.1} cm snow")
}

/// A snow depth shows from 0.5 cm, the first value that rounds to 1 cm.
pub(crate) fn has_snow_depth(centimetres: f64) -> bool {
    centimetres >= 0.5
}

/// The snow on the ground in whole centimetres: `snow depth 12 cm`.
pub(crate) fn snow_depth(centimetres: f64) -> String {
    format!("snow depth {} cm", round(centimetres))
}

/// The height of the 0 °C line: `0 °C at 1400 m`.
pub(crate) fn freezing_level(metres: f64) -> String {
    format!("0 °C at {} m", round(metres))
}

/// The age of a forecast: minutes under one hour, then the steps of `tuilibr::time::age`.
pub(crate) fn age(fetched_at: Timestamp, now: Timestamp) -> String {
    let minutes = now.duration_since(fetched_at).as_secs() / 60;
    match minutes {
        ..1 => "just now".to_owned(),
        1 => "1 minute ago".to_owned(),
        2..60 => format!("{minutes} minutes ago"),
        _ => time::age(fetched_at, now, AgeStyle::Plain),
    }
}

/// A forecast older than this shows its name in the faint style.
const OLD_AFTER: SignedDuration = SignedDuration::from_hours(3);

/// `true` when the forecast is older than 3 hours.
pub(crate) fn is_old(fetched_at: Timestamp, now: Timestamp) -> bool {
    now.duration_since(fetched_at) > OLD_AFTER
}

/// The text of a failed fetch. The time is the forecast that the user sees, in `zone`. Without a
/// forecast, the text has no time.
pub(crate) fn fetch_error(error: &str, fetched_at: Option<Timestamp>, zone: &TimeZone) -> String {
    let error = error.trim_end_matches('.');
    let Some(fetched_at) = fetched_at else {
        return format!("Open-Meteo did not answer: {error}.");
    };
    let time = clock(fetched_at, zone);
    format!("Open-Meteo did not answer: {error}. The forecast is from {time}.")
}

/// The message of the places that dropped out of a fetch, or `None` when no place dropped out.
/// One place gives its name and its reason. Several places give the count, the names and the
/// first reason. `kept` tells whether a place has an old forecast. Only an old forecast stays,
/// and only then the message says so.
pub(crate) fn dropped(dropped: &[Dropped], kept: impl Fn(&Dropped) -> bool) -> Option<String> {
    let reason = |text: &str| text.trim_end_matches('.').to_owned();
    let old = dropped.iter().filter(|one| kept(one)).count();
    match dropped {
        [] => None,
        [one] if old == 1 => Some(format!(
            "No new forecast for {}: {}. The forecast stays as it was.",
            one.place,
            reason(&one.reason)
        )),
        [one] => Some(format!(
            "No forecast for {}: {}.",
            one.place,
            reason(&one.reason)
        )),
        [first, ..] => {
            let names: Vec<&str> = dropped.iter().map(|one| one.place.as_str()).collect();
            let (start, end) = match old {
                0 => ("No forecast", ""),
                all if all == dropped.len() => {
                    ("No new forecast", " The forecasts stay as they were.")
                }
                _ => ("No new forecast", " The old forecasts stay."),
            };
            Some(format!(
                "{start} for {} places: {}. First reason: {}.{end}",
                dropped.len(),
                names.join(", "),
                reason(&first.reason)
            ))
        }
    }
}

/// The weekday, the day and the month in English: `Thu 19 Nov`.
pub(crate) fn date(date: Date) -> String {
    date.strftime("%a %-d %b").to_string()
}

/// The time of day of `instant` in `zone`: `07:34`.
pub(crate) fn clock(instant: Timestamp, zone: &TimeZone) -> String {
    instant
        .to_zoned_datetime(zone.clone())
        .strftime("%H:%M")
        .to_string()
}

/// The zone of a forecast. An unknown name falls back to the offset of the fetch.
pub(crate) fn zone(forecast: &Forecast) -> TimeZone {
    TimeZone::get(&forecast.timezone).unwrap_or_else(|_| {
        TimeZone::fixed(Offset::from_seconds(forecast.utc_offset_seconds).unwrap_or(Offset::UTC))
    })
}

/// The index of the first day of the forecast from the day of `now` on. An old cache starts
/// before today, so the panes skip the past days. A forecast that ends before today gives its
/// length, so the panes show no old day as today.
pub(crate) fn today_index(forecast: &Forecast, now: Timestamp) -> usize {
    let today = now.to_zoned_datetime(zone(forecast)).date();
    forecast
        .days
        .iter()
        .position(|day| day.date >= today)
        .unwrap_or(forecast.days.len())
}

/// The day of `date` counted from the first day of `now` on, for the scroll of `gw` to the
/// start of a trip. `None` for a day before today or outside the forecast.
pub(crate) fn day_offset(forecast: &Forecast, now: Timestamp, date: Date) -> Option<usize> {
    let index = forecast.days.iter().position(|day| day.date == date)?;
    index.checked_sub(today_index(forecast, now))
}

#[cfg(test)]
mod tests;
