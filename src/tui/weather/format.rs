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
mod tests {
    use jiff::civil::date as civil_date;

    use super::*;

    fn dropped_place(place: &str, reason: &str) -> Dropped {
        Dropped {
            id: crate::tui::weather::app::tests::place(place, None, 1.0, 2.0).id(),
            place: place.to_owned(),
            reason: reason.to_owned(),
        }
    }

    #[test]
    fn no_dropped_place_gives_no_message() {
        assert_eq!(dropped(&[], |_| true), None);
    }

    #[test]
    fn one_dropped_place_gives_its_name_and_its_reason() {
        let place = [dropped_place("Leipzig", "no day with a usable hour.")];
        assert_eq!(
            dropped(&place, |_| true).as_deref(),
            Some(
                "No new forecast for Leipzig: no day with a usable hour. The forecast stays as it was."
            )
        );
        // A new place has no old forecast, so nothing stays.
        assert_eq!(
            dropped(&place, |_| false).as_deref(),
            Some("No forecast for Leipzig: no day with a usable hour.")
        );
    }

    #[test]
    fn several_dropped_places_give_one_message_with_the_count() {
        let places = [
            dropped_place("Leipzig", "no value"),
            dropped_place("Lisboa", "other"),
        ];
        assert_eq!(
            dropped(&places, |_| true).as_deref(),
            Some(
                "No new forecast for 2 places: Leipzig, Lisboa. First reason: no value. The forecasts stay as they were."
            )
        );
        assert_eq!(
            dropped(&places, |_| false).as_deref(),
            Some("No forecast for 2 places: Leipzig, Lisboa. First reason: no value.")
        );
        assert_eq!(
            dropped(&places, |one| one.place == "Leipzig").as_deref(),
            Some(
                "No new forecast for 2 places: Leipzig, Lisboa. First reason: no value. The old forecasts stay."
            )
        );
    }

    #[test]
    fn the_current_values_without_data_have_no_text() {
        let mut current = crate::tui::weather::app::tests::forecast(1).current;
        assert_eq!(current_temperature(Some(11.2)).as_deref(), Some("+11°C"));
        assert_eq!(current_temperature(None), None);
        assert_eq!(current_wind(&current, false).as_deref(), Some("↙ 15 km/h"));
        assert_eq!(
            current_wind(&current, true).as_deref(),
            Some("↙ 15—40 km/h")
        );
        current.wind_direction = None;
        assert_eq!(current_wind(&current, true), None);
        current.weather_code = None;
        current.is_day = None;
        let (unknown, is_day) = current_condition(&current);
        assert_eq!(unknown.text, "Unknown weather");
        assert!(is_day);
    }

    #[test]
    fn the_day_offset_counts_from_today_and_skips_the_past_and_the_end() {
        let forecast = crate::tui::weather::app::tests::forecast(7);
        let now = crate::tui::weather::app::tests::now();
        assert_eq!(
            day_offset(&forecast, now, civil_date(2026, 11, 19)),
            Some(0)
        );
        assert_eq!(
            day_offset(&forecast, now, civil_date(2026, 11, 23)),
            Some(4)
        );
        assert_eq!(day_offset(&forecast, now, civil_date(2026, 11, 26)), None);
        assert_eq!(day_offset(&forecast, now, civil_date(2026, 11, 18)), None);
        // An old cache starts two days before today.
        let later: Timestamp = "2026-11-21T10:00:00Z".parse().unwrap();
        assert_eq!(
            day_offset(&forecast, later, civil_date(2026, 11, 23)),
            Some(2)
        );
        assert_eq!(day_offset(&forecast, later, civil_date(2026, 11, 20)), None);
    }

    #[test]
    fn a_glyph_takes_a_slot_of_two_cells() {
        assert_eq!(slot('\u{e30d}'), "\u{e30d} ");
        assert_eq!(with_glyph('\u{e30d}', "Clear sky"), "\u{e30d}  Clear sky");
    }

    #[test]
    fn a_temperature_has_its_sign_and_no_negative_zero() {
        assert_eq!(temperature(11.4), "+11°");
        assert_eq!(temperature(0.4), "0°");
        assert_eq!(temperature(-0.4), "0°");
        assert_eq!(temperature(-3.6), "-4°");
        assert_eq!(degrees(10.5), "11");
        assert_eq!(degrees(-0.2), "0");
        assert_eq!(degrees(-8.0), "-8");
    }

    #[test]
    fn coordinates_have_their_decimals_and_hemispheres() {
        assert_eq!(coordinates(51.33962, 12.37129, 4), "51.3396, 12.3713");
        assert_eq!(coordinates(51.33962, 12.37129, 2), "51.34, 12.37");
        assert_eq!(hemispheres(51.33962, 12.37129), "51.34°N 12.37°E");
        assert_eq!(hemispheres(-33.85, -9.14), "33.85°S 9.14°W");
    }

    #[test]
    fn the_arrow_points_where_the_wind_goes() {
        for (from, arrow) in [
            (0, '↓'),
            (45, '↙'),
            (90, '←'),
            (135, '↖'),
            (180, '↑'),
            (225, '↗'),
            (270, '→'),
            (315, '↘'),
            (359, '↓'),
            (22, '↓'),
            (23, '↙'),
        ] {
            assert_eq!(wind_arrow(from), arrow, "{from}");
        }
        assert_eq!(wind(14.6, 45), "↙ 15 km/h");
    }

    #[test]
    fn the_age_counts_minutes_under_an_hour() {
        let then: Timestamp = "2026-11-19T14:00:00Z".parse().unwrap();
        let after = |seconds: i64| then.checked_add(SignedDuration::from_secs(seconds));
        assert_eq!(age(then, after(30).unwrap()), "just now");
        assert_eq!(age(then, after(60).unwrap()), "1 minute ago");
        assert_eq!(age(then, after(4 * 60 + 5).unwrap()), "4 minutes ago");
        assert_eq!(age(then, after(3 * 3600).unwrap()), "3 hours ago");
        assert_eq!(age(after(60).unwrap(), then), "just now");
    }

    #[test]
    fn a_forecast_is_old_after_three_hours() {
        let then: Timestamp = "2026-11-19T10:00:00Z".parse().unwrap();
        let later = |minutes: i64| {
            then.checked_add(SignedDuration::from_mins(minutes))
                .unwrap()
        };
        assert!(!is_old(then, later(179)));
        assert!(!is_old(then, later(180)));
        assert!(is_old(then, later(181)));
    }

    #[test]
    fn a_fetch_error_names_the_time_of_the_forecast() {
        let then: Timestamp = "2026-11-19T14:02:00Z".parse().unwrap();
        assert_eq!(
            fetch_error("timeout", Some(then), &TimeZone::UTC),
            "Open-Meteo did not answer: timeout. The forecast is from 14:02."
        );
        assert_eq!(
            fetch_error("timeout.", None, &TimeZone::UTC),
            "Open-Meteo did not answer: timeout."
        );
    }

    #[test]
    fn dates_and_clocks_are_english_and_local() {
        assert_eq!(date(civil_date(2026, 11, 19)), "Thu 19 Nov");
        let instant: Timestamp = "2026-11-19T06:34:00Z".parse().unwrap();
        let berlin = TimeZone::get("Europe/Berlin").unwrap();
        assert_eq!(clock(instant, &berlin), "07:34");
        assert_eq!(clock(instant, &TimeZone::UTC), "06:34");
    }

    #[test]
    fn the_place_list_groups_the_temperatures_and_the_rain_of_today() {
        let mut day = crate::tui::weather::app::tests::forecast(1).days.remove(0);
        assert_eq!(day_temperatures(&day), "▲11 ▼8");
        assert_eq!(day_rain(&day), "3.6mm 82%");
        day.precipitation_probability_max = None;
        assert_eq!(day_rain(&day), "3.6mm", "no probability");
        day.precipitation_sum = 0.04;
        day.precipitation_probability_max = Some(30);
        assert_eq!(day_rain(&day), "0.0mm", "a dry day shows no probability");
        day.temperature_min = -0.4;
        assert_eq!(day_temperatures(&day), "▲11 ▼0");
    }

    #[test]
    fn a_rain_amount_of_the_scale_drops_the_decimal_of_whole_millimetres() {
        assert_eq!(millimetres(4.0), "4 mm");
        assert_eq!(millimetres(0.5), "0.5 mm");
        assert_eq!(millimetres(12.0), "12 mm");
    }

    #[test]
    fn the_header_rain_has_a_space_and_the_probability_only_when_it_rains() {
        let mut day = crate::tui::weather::app::tests::forecast(1).days.remove(0);
        assert_eq!(header_rain(&day), "3.6 mm 82%");
        day.precipitation_sum = 0.04;
        assert_eq!(header_rain(&day), "0.0 mm");
        day.precipitation_sum = 0.1;
        assert_eq!(header_rain(&day), "0.1 mm 82%");
    }

    #[test]
    fn the_wind_is_a_range_up_to_the_gusts_when_open_meteo_sends_them() {
        assert_eq!(wind_with_gusts(15.2, 45, Some(39.6)), "↙ 15—40 km/h");
        assert_eq!(wind_with_gusts(15.2, 45, None), "↙ 15 km/h");
        assert_eq!(wind_with_gusts(15.2, 45, Some(15.4)), "↙ 15 km/h");
        assert_eq!(wind_with_gusts(15.2, 45, Some(10.0)), "↙ 15 km/h");
        let mut day = crate::tui::weather::app::tests::forecast(1).days.remove(0);
        assert_eq!(day_wind(&day), "↙ 23—45 km/h");
        day.wind_gusts_max = None;
        assert_eq!(day_wind(&day), "↙ 23 km/h");
    }

    #[test]
    fn the_new_values_have_their_units() {
        assert_eq!(uv_index(4.6), "UV 5");
        assert_eq!(uv_index(0.45), "UV 0");
        assert_eq!(sunshine(22_320.0), "6.2 h sun");
        assert_eq!(sunshine(0.0), "0.0 h sun");
        assert_eq!(snowfall(2.63), "2.6 cm snow");
        assert_eq!(snow_depth(12.4), "snow depth 12 cm");
        assert_eq!(freezing_level(1400.0), "0 °C at 1400 m");
    }

    #[test]
    fn snow_shows_from_a_tenth_of_a_centimetre() {
        assert!(has_snow(0.1));
        assert!(has_snow(0.05));
        assert!(!has_snow(0.04));
        assert!(!has_snow(0.0));
        assert!(has_snow_depth(0.5));
        assert_eq!(snow_depth(0.5), "snow depth 1 cm");
        assert!(!has_snow_depth(0.3), "a thin cover would read 0 cm");
    }
}
