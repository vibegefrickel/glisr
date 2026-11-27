//! Forecast tests: the fixtures and the shared helpers. Each topic has its own file.

use super::*;

mod answer;
mod current;
mod days;
mod fetch;

const LEIPZIG: &str = include_str!("../../fixtures/leipzig.json");
const LEIPZIG_LISBOA: &str = include_str!("../../fixtures/leipzig_lisboa.json");

fn fetched_at() -> Timestamp {
    "2026-11-19T14:50:00Z".parse().unwrap()
}

fn parse(text: &str) -> anyhow::Result<Vec<Forecast>> {
    Answer::from_value(serde_json::from_str(text)?)?
        .into_forecasts(fetched_at(), &[])
        .into_iter()
        .collect()
}

fn place(latitude: f64, longitude: f64) -> Place {
    Place::at(latitude, longitude)
}

fn leipzig_and_lisboa() -> Vec<Place> {
    vec![place(51.34, 12.37), place(38.72, -9.14)]
}

/// The one-place fixture with a change, parsed.
fn changed(change: impl FnOnce(&mut Value)) -> anyhow::Result<Vec<Forecast>> {
    let mut value: Value = serde_json::from_str(LEIPZIG)?;
    change(&mut value);
    parse(&value.to_string())
}

fn assert_twelve_full_days(forecast: &Forecast) {
    assert_eq!(forecast.days.len(), 12);
    for day in &forecast.days {
        assert_eq!(day.hours.len(), 24, "{}", day.date);
        assert!(day.hours.iter().all(|hour| hour.time.date() == day.date));
        assert_eq!(day.hours[0].time.hour(), 0);
        assert_eq!(day.hours[23].time.hour(), 23);
    }
}
