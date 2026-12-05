//! The lines of the Forecast box: one line per day of the adventure with the weekday and the
//! date, the WMO text, the temperatures, the rain and the wind. A state without days gives one
//! note line.

use ratatui::text::{Line, Span};

use crate::{
    meteo::codes,
    model::{Adventure, Day},
    tui::{
        frame::{self, truncate_width},
        routes::app::{App, ForecastState},
        weather::format,
    },
};

/// The lines of the forecast of `adventure`, each cut to `width` cells.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the Forecast box of details-boxes")
)]
pub(super) fn forecast_lines(app: &App, adventure: &Adventure, width: usize) -> Vec<Line<'static>> {
    let note = |text: String| {
        vec![Line::from(Span::styled(
            truncate_width(&text, width),
            frame::note(),
        ))]
    };
    match app.forecast(adventure.id) {
        ForecastState::NoDates => note("No dates".to_owned()),
        ForecastState::OutOfRange => note("No forecast yet".to_owned()),
        ForecastState::NoTrack => note("No track for a forecast".to_owned()),
        ForecastState::Loading => note("Loading the forecast …".to_owned()),
        ForecastState::Failed(error) => note(format!("No forecast: {error}")),
        ForecastState::Days(days) if days.is_empty() => note("No forecast yet".to_owned()),
        ForecastState::Days(days) => days
            .into_iter()
            .map(|day| Line::from(truncate_width(&day_text(day), width)))
            .collect(),
    }
}

/// One day: `Fri 20 Nov  Rain  ▲11 ▼8  3.6 mm 82%  ↙ 23—45 km/h`.
fn day_text(day: &Day) -> String {
    format!(
        "{}  {}  {}  {}  {}",
        format::date(day.date),
        codes::condition(day.weather_code).text,
        format::day_temperatures(day),
        format::header_rain(day),
        format::day_wind(day)
    )
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;
    use crate::{
        meteo::route::Stamp,
        tui::{routes::app::tests::app, weather::app::tests::forecast},
    };

    fn texts(lines: &[Line<'_>]) -> Vec<String> {
        lines.iter().map(ToString::to_string).collect()
    }

    /// The text of the ridge trip with the dates from `start` to `end` and the result `result`.
    fn lines_of(
        dates: (jiff::civil::Date, jiff::civil::Date),
        result: Option<Result<crate::model::Forecast, String>>,
        width: usize,
    ) -> Vec<String> {
        let mut app = app();
        app.adventures[0].start_date = Some(dates.0);
        app.adventures[0].end_date = Some(dates.1);
        if let Some(result) = result {
            let stamp = Stamp::of(&app.adventures[0]).unwrap();
            app.forecast_fetched(app.adventures[0].id, stamp, result, Instant::now());
        }
        texts(&forecast_lines(&app, &app.adventures[0], width))
    }

    #[test]
    fn each_day_of_the_adventure_gets_one_line() {
        let dates = (
            jiff::civil::date(2026, 11, 20),
            jiff::civil::date(2026, 11, 21),
        );
        let lines = lines_of(dates, Some(Ok(forecast(4))), 80);
        assert_eq!(
            lines,
            [
                "Fri 20 Nov  Slight rain showers  ▲10 ▼7  3.6 mm 82%  ↙ 23—45 km/h",
                "Sat 21 Nov  Overcast  ▲9 ▼6  3.6 mm 82%  ↙ 23—45 km/h",
            ]
        );
    }

    #[test]
    fn a_line_is_cut_to_the_width() {
        let day = jiff::civil::date(2026, 11, 20);
        let lines = lines_of((day, day), Some(Ok(forecast(4))), 16);
        assert_eq!(lines.len(), 1);
        assert_eq!(frame::display_width(&lines[0]), 16);
        let error = lines_of((day, day), Some(Err("no network".to_owned())), 8);
        assert_eq!(frame::display_width(&error[0]), 8);
    }

    #[test]
    fn the_states_without_days_give_one_note() {
        let mut app = app();
        let line =
            |app: &App, index: usize| texts(&forecast_lines(app, &app.adventures[index], 60));
        assert_eq!(line(&app, 1), ["No dates"]);
        assert_eq!(line(&app, 0), ["No forecast yet"]);
        let today = app.today();
        app.adventures[0].start_date = Some(today);
        app.adventures[0].end_date = None;
        assert_eq!(line(&app, 0), ["Loading the forecast …"]);
        app.adventures[0].tracks.clear();
        assert_eq!(line(&app, 0), ["No track for a forecast"]);
        let day = jiff::civil::date(2026, 11, 20);
        let failed = lines_of((day, day), Some(Err("no network".to_owned())), 60);
        assert_eq!(failed, ["No forecast: no network"]);
        // A forecast without a day of the adventure is no forecast yet.
        let later = jiff::civil::date(2026, 11, 25);
        assert_eq!(
            lines_of((later, later), Some(Ok(forecast(4))), 60),
            ["No forecast yet"]
        );
    }
}
