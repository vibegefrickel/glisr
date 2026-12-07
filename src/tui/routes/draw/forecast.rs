//! The lines of the Forecast box: the sunrise and the sunset of the first day at the start of
//! the track, then one line per day of the adventure with the weekday and the date, the WMO
//! text, the temperatures, the rain and the wind. A state without days gives one note line.

use jiff::{Timestamp, civil::Date, tz::TimeZone};
use ratatui::text::{Line, Span};

use crate::{
    meteo::{codes, route},
    model::{Adventure, Coordinate, Day},
    sky::{Polar, sun_times},
    tui::{
        frame::{self, truncate_width},
        routes::app::{App, ForecastState},
        weather::format,
    },
};

/// `weather-sunrise`.
const SUNRISE: char = '\u{e34c}';
/// `weather-sunset`.
const SUNSET: char = '\u{e34d}';

/// The lines of the forecast of `adventure`, each cut to `width` cells. The line of the sun comes
/// first. It needs no forecast, so it also shows for a trip beyond the days of Open-Meteo.
pub(super) fn forecast_lines(app: &App, adventure: &Adventure, width: usize) -> Vec<Line<'static>> {
    let sun = route::Stamp::of(adventure, app.today())
        .map(|stamp| sun_text(stamp.start, stamp.point, &app.zone))
        .map(|text| Line::from(Span::styled(truncate_width(&text, width), frame::heading())));
    sun.into_iter()
        .chain(weather_lines(app, adventure, width))
        .collect()
}

/// The sunrise, the sunset and the daylight of `date` at `point` in `zone`:
/// `<sunrise> 07:34  <sunset> 16:17  8:43 h daylight`. A polar day or night says so.
fn sun_text(date: Date, point: Coordinate, zone: &TimeZone) -> String {
    let sun = sun_times(date, point.latitude, point.longitude);
    // The nearest minute, as the sun row of the Weather tab.
    let time = |seconds: i64| {
        Timestamp::from_second(seconds + 30).map_or_else(
            |_| "--:--".to_owned(),
            |instant| format::clock(instant, zone),
        )
    };
    match (sun.sunrise, sun.sunset, sun.polar) {
        (Some(sunrise), Some(sunset), _) => {
            let minutes = (sunset - sunrise + 30) / 60;
            format!(
                "{}  {}  {}:{:02} h daylight",
                format::with_glyph(SUNRISE, &time(sunrise)),
                format::with_glyph(SUNSET, &time(sunset)),
                minutes / 60,
                minutes % 60
            )
        }
        (_, _, Some(Polar::Day)) => "no sunset: polar day".to_owned(),
        (_, _, Some(Polar::Night)) => "no sunrise: polar night".to_owned(),
        (sunrise, sunset, None) => [(SUNRISE, sunrise), (SUNSET, sunset)]
            .into_iter()
            .filter_map(|(glyph, seconds)| Some(format::with_glyph(glyph, &time(seconds?))))
            .collect::<Vec<_>>()
            .join("  "),
    }
}

/// The lines of the days of the forecast, or one note line.
fn weather_lines(app: &App, adventure: &Adventure, width: usize) -> Vec<Line<'static>> {
    let note = |text: String| {
        vec![Line::from(Span::styled(
            truncate_width(&text, width),
            frame::note(),
        ))]
    };
    // A trip in the past gets the weather that was, and no forecast.
    let past = route::days(adventure, app.today()).is_some_and(|(_, end)| end < app.today());
    let out_of_range = if past {
        "No weather data"
    } else {
        "No forecast yet"
    };
    match app.forecast(adventure.id) {
        ForecastState::NoDates => note("No dates".to_owned()),
        ForecastState::OutOfRange => note(out_of_range.to_owned()),
        ForecastState::NoTrack => note("No track for a forecast".to_owned()),
        ForecastState::Loading => note("Loading the forecast …".to_owned()),
        ForecastState::Failed(error) => note(format!("No forecast: {error}")),
        ForecastState::Days(days) if days.is_empty() => note(out_of_range.to_owned()),
        ForecastState::Days(days) => days
            .into_iter()
            .map(|day| Line::from(truncate_width(&day_text(day), width)))
            .collect(),
    }
}

/// The weather of all days of the adventure in one text, for the header: the condition of the
/// worst day, the highest and the lowest temperature, and the rain sum. `None` without days.
pub(super) fn summary(app: &App, adventure: &Adventure) -> Option<String> {
    let ForecastState::Days(days) = app.forecast(adventure.id) else {
        return None;
    };
    let (first, rest) = days.split_first()?;
    let mut whole = (*first).clone();
    for day in rest {
        whole.weather_code = whole.weather_code.max(day.weather_code);
        whole.temperature_max = whole.temperature_max.max(day.temperature_max);
        whole.temperature_min = whole.temperature_min.min(day.temperature_min);
        whole.precipitation_sum += day.precipitation_sum;
        whole.precipitation_probability_max = whole
            .precipitation_probability_max
            .max(day.precipitation_probability_max);
    }
    Some(format!(
        "{} {} {}",
        codes::condition(whole.weather_code).text,
        format::day_temperatures(&whole),
        format::header_rain(&whole)
    ))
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

    use jiff::ToSpan;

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
        dates: (Date, Date),
        result: Option<Result<crate::model::Forecast, String>>,
        width: usize,
    ) -> Vec<String> {
        let mut app = app();
        app.adventures[0].start_date = Some(dates.0);
        app.adventures[0].end_date = Some(dates.1);
        if let Some(result) = result {
            let stamp = Stamp::of(&app.adventures[0], app.today()).unwrap();
            app.forecast_fetched(app.adventures[0].id, stamp, result, Instant::now());
        }
        texts(&weather_lines(&app, &app.adventures[0], width))
    }

    #[test]
    fn the_sun_line_comes_first_and_needs_no_forecast() {
        let mut app = app();
        let today = app.today();
        app.adventures[0].start_date = Some(today.saturating_add(40.days()));
        let lines = texts(&forecast_lines(&app, &app.adventures[0], 80));
        assert_eq!(lines.len(), 2, "{lines:?}");
        assert!(lines[0].ends_with(" h daylight"), "{lines:?}");
        assert_eq!(lines[1], "No forecast yet");
        // Without dates, the box has no sun line.
        assert_eq!(
            texts(&forecast_lines(&app, &app.adventures[1], 80)),
            ["No dates"]
        );
    }

    #[test]
    fn the_sun_text_gives_the_times_the_daylight_and_the_polar_days() {
        let at = |latitude, longitude| Coordinate {
            latitude,
            longitude,
        };
        let summer = jiff::civil::date(2026, 6, 21);
        let text = sun_text(summer, at(50.9, 10.3), &TimeZone::UTC);
        // 05:05 and 21:37 in summer time.
        assert_eq!(text, "\u{e34c}  03:05  \u{e34d}  19:37  16:32 h daylight");
        let svalbard = at(78.2, 15.6);
        assert_eq!(
            sun_text(summer, svalbard, &TimeZone::UTC),
            "no sunset: polar day"
        );
        let winter = jiff::civil::date(2026, 12, 21);
        assert_eq!(
            sun_text(winter, svalbard, &TimeZone::UTC),
            "no sunrise: polar night"
        );
    }

    #[test]
    fn the_summary_takes_the_worst_day_the_extremes_and_the_rain_sum() {
        let mut app = app();
        app.adventures[0].start_date = Some(jiff::civil::date(2026, 11, 20));
        app.adventures[0].end_date = Some(jiff::civil::date(2026, 11, 21));
        assert_eq!(summary(&app, &app.adventures[0]), None);
        let stamp = Stamp::of(&app.adventures[0], app.today()).unwrap();
        app.forecast_fetched(app.adventures[0].id, stamp, Ok(forecast(4)), Instant::now());
        assert_eq!(
            summary(&app, &app.adventures[0]).as_deref(),
            Some("Slight rain showers ▲10 ▼6 7.2 mm 82%")
        );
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
        let line = |app: &App, index: usize| texts(&weather_lines(app, &app.adventures[index], 60));
        assert_eq!(line(&app, 1), ["No dates"]);
        // The trip of the fixture lies more than 70 days back.
        assert_eq!(line(&app, 0), ["No weather data"]);
        let today = app.today();
        app.adventures[0].start_date = Some(today.saturating_add(20.days()));
        assert_eq!(line(&app, 0), ["No forecast yet"]);
        app.adventures[0].start_date = Some(today);
        app.adventures[0].end_date = None;
        assert_eq!(line(&app, 0), ["Loading the forecast …"]);
        app.adventures[0].tracks.clear();
        assert_eq!(line(&app, 0), ["No track for a forecast"]);
        let day = jiff::civil::date(2026, 11, 20);
        let failed = lines_of((day, day), Some(Err("no network".to_owned())), 60);
        assert_eq!(failed, ["No forecast: no network"]);
        // A forecast without a day of the adventure is no forecast yet.
        let later = today.saturating_add(3.days());
        assert_eq!(
            lines_of((later, later), Some(Ok(forecast(4))), 60),
            ["No forecast yet"]
        );
    }
}
