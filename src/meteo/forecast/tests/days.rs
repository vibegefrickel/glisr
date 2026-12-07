//! The days and the hours: their values, the optional columns, the sun times and the drop of
//! a row with a `null`.

use jiff::civil::Date;
use serde_json::json;

use super::*;

#[test]
fn a_missing_or_null_new_column_is_no_value() {
    let forecasts = changed(|value| {
        let hourly = value["hourly"].as_object_mut().unwrap();
        hourly.remove("wind_gusts_10m");
        hourly["snowfall"][0] = Value::Null;
        let daily = value["daily"].as_object_mut().unwrap();
        daily.remove("uv_index_max");
        daily.remove("sunshine_duration");
        daily["wind_gusts_10m_max"][0] = Value::Null;
        daily["snowfall_sum"] = json!([]);
    })
    .unwrap();
    let day = &forecasts[0].days[0];
    assert_eq!(day.hours[0].wind_gusts, None);
    assert_eq!(day.hours[0].snowfall, None);
    assert_eq!(day.hours[1].snowfall, Some(0.0));
    assert_eq!(day.wind_gusts_max, None);
    assert_eq!(day.snowfall_sum, None);
    assert_eq!(day.uv_index_max, None);
    assert_eq!(day.sunshine_duration, None);
    assert_eq!(forecasts[0].days[1].wind_gusts_max, Some(41.0));
}

#[test]
fn the_fixture_has_snow_in_the_hours_and_in_the_sum() {
    let forecast = &parse(LEIPZIG).unwrap()[0];
    let day = &forecast.days[7];
    assert_eq!(day.snowfall_sum, Some(2.63));
    assert_eq!(day.hours[20].snowfall, Some(0.63));
    assert_eq!(day.hours[0].snowfall, Some(0.0));
    assert_eq!(forecast.days[2].sunshine_duration, Some(26218.91));
    assert_eq!(forecast.days[2].uv_index_max, Some(1.4));
}

#[test]
fn the_first_day_has_its_hours_and_its_daily_values() {
    let day = &parse(LEIPZIG).unwrap()[0].days[0];
    assert_eq!(day.date.to_string(), "2026-11-19");
    assert_eq!(day.weather_code, 80);
    assert!((day.temperature_max - 10.7).abs() < 1e-9);
    assert!((day.temperature_min - 8.4).abs() < 1e-9);
    assert!((day.precipitation_sum - 3.4).abs() < 1e-9);
    assert_eq!(day.precipitation_probability_max, Some(100));
    assert!((day.wind_speed_max - 16.8).abs() < 1e-9);
    assert_eq!(day.wind_direction_dominant, 219);
    assert_eq!(day.wind_gusts_max, Some(39.6));
    assert_eq!(day.snowfall_sum, Some(0.0));
    assert_eq!(day.uv_index_max, Some(0.6));
    assert_eq!(day.sunshine_duration, Some(0.0));
    assert_eq!(day.hours[0].wind_gusts, Some(34.9));
    let night = &day.hours[0];
    assert_eq!(night.time.to_string(), "2026-11-19T00:00:00");
    assert!(!night.is_day);
    assert!(day.hours[12].is_day);
}

#[test]
fn a_null_probability_is_no_value() {
    let forecasts = changed(|value| {
        value["hourly"]["precipitation_probability"][3] = Value::Null;
        value["daily"]["precipitation_probability_max"][0] = Value::Null;
        // The end of a long forecast: the last day has no probability at all.
        for hour in 264..288 {
            value["hourly"]["precipitation_probability"][hour] = Value::Null;
        }
        value["daily"]["precipitation_probability_max"][11] = Value::Null;
    })
    .unwrap();
    let last = &forecasts[0].days[11];
    assert_eq!(last.precipitation_probability_max, None);
    assert!(
        last.hours
            .iter()
            .all(|hour| hour.precipitation_probability.is_none())
    );
    assert_eq!(
        forecasts[0].days[0].hours[3].precipitation_probability,
        None
    );
    assert_eq!(forecasts[0].days[0].precipitation_probability_max, None);
}

#[test]
fn a_null_in_an_hourly_column_drops_only_that_hour() {
    let forecasts = changed(|value| {
        value["hourly"]["temperature_2m"][5] = Value::Null;
        value["hourly"]["is_day"][30] = Value::Null;
    })
    .unwrap();
    let days = &forecasts[0].days;
    assert_eq!(days.len(), 12);
    assert_eq!(days[0].hours.len(), 23);
    assert!(days[0].hours.iter().all(|hour| hour.time.hour() != 5));
    assert_eq!(days[1].hours.len(), 23);
    assert!(days[2..].iter().all(|day| day.hours.len() == 24));
}

#[test]
fn a_null_in_a_daily_column_drops_only_that_day() {
    let forecasts = changed(|value| value["daily"]["precipitation_sum"][11] = Value::Null).unwrap();
    let days = &forecasts[0].days;
    assert_eq!(days.len(), 11);
    assert!(days.iter().all(|day| day.hours.len() == 24));
}

#[test]
fn a_day_with_only_null_hours_drops_out() {
    let forecasts = changed(|value| {
        for row in 0..24 {
            value["hourly"]["weather_code"][row] = Value::Null;
        }
    })
    .unwrap();
    assert_eq!(forecasts[0].days.len(), 11);
}

#[test]
fn a_place_without_a_usable_hour_is_an_error() {
    let error = changed(|value| {
        let rows = value["hourly"]["time"].as_array().map_or(0, Vec::len);
        for row in 0..rows {
            value["hourly"]["wind_speed_10m"][row] = Value::Null;
        }
    })
    .unwrap_err();
    let text = format!("{error:#}");
    assert!(text.contains("no day with a usable hour"), "{text}");
    assert!(
        text.contains("first drop: hourly wind_speed_10m has no value in row 0"),
        "{text}"
    );
    assert!(text.contains("forecast 1"), "{text}");
}

#[test]
fn a_short_column_drops_the_rows_without_a_value() {
    let error = changed(|value| {
        value["daily"]["wind_speed_10m_max"] = json!([]);
    })
    .unwrap_err();
    let text = format!("{error:#}");
    assert!(
        text.contains("first drop: daily wind_speed_10m_max has no value in row 0"),
        "{text}"
    );
}

#[test]
fn a_day_without_hours_is_an_error() {
    let error = changed(|value| {
        value["daily"]["time"][11] = json!("2026-12-24");
    })
    .unwrap_err();
    let text = format!("{error:#}");
    assert!(text.contains("2026-12-24 has no hours"), "{text}");
}

/// The fixture with 12 days from `first` and the offset `offset_seconds` of Europe/Berlin: the
/// hour labels of Open-Meteo, all at that one offset.
fn berlin_from(first: &str, offset_seconds: i32) -> Forecast {
    let first: Date = first.parse().unwrap();
    let mut forecasts = changed(|value| {
        value["utc_offset_seconds"] = json!(offset_seconds);
        value["timezone"] = json!("Europe/Berlin");
        let days: Vec<Date> = (0..12)
            .map(|day| first + jiff::Span::new().days(day))
            .collect();
        value["daily"]["time"] = json!(days);
        let hours: Vec<String> = days
            .iter()
            .flat_map(|day| {
                (0..24).map(|hour| day.at(hour, 0, 0, 0).strftime("%Y-%m-%dT%H:%M").to_string())
            })
            .collect();
        value["hourly"]["time"] = json!(hours);
    })
    .unwrap();
    forecasts.remove(0)
}

#[test]
fn the_hours_across_a_change_of_the_summer_time_get_the_wall_clock_time() {
    // Labelled with the winter offset, the summer hours are one hour later.
    let forecast = berlin_from("2026-10-20", 3600);
    let hours = |index: usize| {
        let day = &forecast.days[index];
        assert!(day.hours.iter().all(|hour| hour.time.date() == day.date));
        day.hours
            .iter()
            .map(|hour| hour.time.hour())
            .collect::<Vec<_>>()
    };
    assert_eq!(forecast.days.len(), 12);
    assert_eq!(hours(0), (1..24).collect::<Vec<_>>());
    assert_eq!(hours(4), (0..24).collect::<Vec<_>>());
    // 25 October has 25 hours: 2:00 comes twice.
    let mut autumn: Vec<i8> = (0..24).collect();
    autumn.insert(2, 2);
    assert_eq!(hours(5), autumn);
    assert_eq!(hours(6), (0..24).collect::<Vec<_>>());
    // Labelled with the summer offset, the winter hours are one hour earlier. The first hour
    // belongs to the day before the first day and drops, and the last day has 23 hours.
    let forecast = berlin_from("2026-10-26", 7200);
    assert_eq!(forecast.days.len(), 12);
    assert_eq!(forecast.days[0].hours.len(), 24);
    assert_eq!(forecast.days[0].hours[0].time.hour(), 0);
    assert_eq!(forecast.days[11].hours.len(), 23);
}
