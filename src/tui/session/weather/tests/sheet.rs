//! `:sheet` of the Weather tab: the PDF of the forecast of the selected place. No test opens a
//! viewer.

use jiff::tz::TimeZone;

use super::*;
use crate::{
    model::Forecast,
    tui::{command::Command as LineCommand, weather::app::tests::forecast},
};

/// The forecast of the tests with its first day moved to today in Berlin.
fn from_today(mut forecast: Forecast) -> Forecast {
    let berlin = TimeZone::get("Europe/Berlin").unwrap();
    let today = Timestamp::now().to_zoned_datetime(berlin).date();
    let shift = forecast.days[0].date.until(today).unwrap();
    for day in &mut forecast.days {
        day.date = day.date.checked_add(shift).unwrap();
        for hour in &mut day.hours {
            hour.time = hour.time.checked_add(shift).unwrap();
        }
    }
    forecast
}

#[test]
fn sheet_without_a_place_or_a_forecast_shows_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = wired(dir.path(), Vec::new());
    session.tab_command(LineCommand::Sheet, "");
    let error = session.app.status.error.take().unwrap();
    assert!(error.starts_with("No place is selected"), "{error}");
    let (mut session, _messages) = wired(dir.path(), vec![fixture_place()]);
    session.tab_command(LineCommand::Sheet, "");
    let error = session.app.status.error.take().unwrap();
    assert!(error.contains("No forecast for Leipzig, Saxony"), "{error}");
    assert!(!Paths::below(dir.path()).sheets_dir().exists());
}

#[test]
fn sheet_writes_the_forecast_of_the_selected_place_and_opens_it() {
    if crate::sheet::pdf::tests::menlo().is_none() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let place = fixture_place();
    let (mut session, _messages) = wired(dir.path(), vec![place.clone()]);
    session
        .app
        .forecasts
        .insert(place.id(), from_today(forecast(16)));
    session.tab_command(LineCommand::Sheet, "");
    assert_eq!(session.app.status.error, None);
    let text = session.app.status.text.clone();
    let path = text.strip_prefix("sheet: ").unwrap();
    let name = format!("weather-{}-leipzig-saxony.pdf", place.id());
    assert!(path.ends_with(&name), "{path}");
    assert!(std::fs::read(path).unwrap().starts_with(b"%PDF"));
    // A failed open names the error.
    session.open_sheet = |_| Err(std::io::Error::other("no viewer"));
    session.tab_command(LineCommand::Sheet, "");
    let error = session.app.status.error.clone().unwrap();
    assert!(error.contains("no viewer"), "{error}");
}
