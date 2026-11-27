//! The shape of the answer: an object for one place, an array for several, and an answer
//! without a forecast.

use super::*;

#[test]
fn the_fixture_of_one_place_is_an_object_and_parses() {
    assert!(LEIPZIG.starts_with('{'));
    let forecasts = parse(LEIPZIG).unwrap();
    assert_eq!(forecasts.len(), 1);
    let forecast = &forecasts[0];
    assert_eq!(forecast.timezone, "Europe/Berlin");
    assert_eq!(forecast.utc_offset_seconds, 3600);
    assert!((forecast.elevation - 111.0).abs() < 1e-9);
    assert_eq!(forecast.fetched_at, fetched_at());
    assert_twelve_full_days(forecast);
}

#[test]
fn the_fixture_of_two_places_is_an_array_and_parses() {
    assert!(LEIPZIG_LISBOA.starts_with('['));
    let forecasts = parse(LEIPZIG_LISBOA).unwrap();
    assert_eq!(forecasts.len(), 2);
    assert_eq!(forecasts[0].timezone, "Europe/Berlin");
    assert_eq!(forecasts[1].timezone, "Europe/Lisbon");
    assert_eq!(forecasts[1].utc_offset_seconds, 0);
    for forecast in &forecasts {
        assert_twelve_full_days(forecast);
        assert!(forecast.current.wind_gusts.is_some());
        assert!(forecast.current.freezing_level.is_some());
    }
}

#[test]
fn an_answer_without_nulls_keeps_all_hours() {
    let forecasts = parse(LEIPZIG).unwrap();
    assert_twelve_full_days(&forecasts[0]);
}

#[test]
fn an_answer_without_a_forecast_is_an_error() {
    let error =
        parse(r#"{"error":true,"reason":"Latitude must be in range of -90 to 90."}"#).unwrap_err();
    assert!(format!("{error:#}").contains("missing field"), "{error:#}");
    assert!(parse("[]").unwrap().is_empty());
}
