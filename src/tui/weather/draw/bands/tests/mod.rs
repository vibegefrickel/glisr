//! Band tests: the shared helpers. Each topic has its own file.

use ratatui::{Terminal, backend::TestBackend, buffer::Buffer};

use super::*;
use crate::{chart::colors, tui::weather::app::tests::forecast};

mod charts;
mod now;
mod scales;

/// 15:04 on 2026-11-19, the time of every test draw, in the local time of the place.
fn now() -> DateTime {
    jiff::civil::date(2026, 11, 19).at(15, 4, 0, 0)
}

/// The columns of the gutter: 6 label columns and the y-axis.
const CHART_X: u16 = 7;

/// A pane in which each day of a band of 3 gets 20 columns: 7 for the gutter, 60 for the
/// charts and 2 for the midnight lines.
const WIDTH: u16 = 69;

/// The band of the days `days` of `forecast`, in bands of 3 days.
fn view(forecast: &Forecast, days: Range<usize>) -> BandView<'_> {
    BandView {
        forecast,
        days,
        band_days: 3,
        scale: Scale::of(forecast),
        now: now(),
    }
}

/// The buffer of `view` drawn into a pane of `width` × `height`.
fn drawn(view: &BandView<'_>, width: u16, height: u16) -> Buffer {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    terminal
        .draw(|frame| draw_band(frame, view, frame.area()))
        .unwrap();
    terminal.backend().buffer().clone()
}

/// A time on no day of the test forecasts, so no band shows the current time.
fn no_today(mut view: BandView<'_>) -> BandView<'_> {
    view.now = jiff::civil::date(2027, 1, 1).at(12, 0, 0, 0);
    view
}

/// The rows of `buffer` as text.
fn text_rows(buffer: &Buffer) -> Vec<String> {
    (0..buffer.area.height)
        .map(|y| {
            (0..buffer.area.width)
                .map(|x| buffer[(x, y)].symbol())
                .collect()
        })
        .collect()
}

/// The rows, for the message of a failed test.
fn shown(rows: &[String]) -> String {
    format!("\n{}", rows.join("\n"))
}

/// The text of the chart columns of the row `y`: right of the gutter.
fn chart_text(buffer: &Buffer, y: u16) -> String {
    (CHART_X..buffer.area.width)
        .map(|x| buffer[(x, y)].symbol())
        .collect()
}

/// A forecast of `days` days whose temperature rises by one degree each hour from `start`. The
/// daily maximum and minimum follow the hours.
fn rising(days: usize, start: f64) -> Forecast {
    let mut forecast = forecast(days);
    let hours = forecast.days.iter_mut().flat_map(|day| &mut day.hours);
    for (index, hour) in hours.enumerate() {
        hour.temperature = start + index as f64;
    }
    for day in &mut forecast.days {
        let temperatures = day.hours.iter().map(|hour| hour.temperature);
        day.temperature_min = temperatures.clone().fold(f64::INFINITY, f64::min);
        day.temperature_max = temperatures.fold(f64::NEG_INFINITY, f64::max);
    }
    forecast
}

#[test]
fn the_scale_spans_the_whole_forecast() {
    let forecast = forecast(12);
    let scale = Scale::of(&forecast);
    assert_eq!((scale.lowest, scale.highest), (-4.0, 12.0), "1 °C of room");
    assert!((scale.rain - 1.1).abs() < 1e-9, "1 mm above 0.1 mm");
    let empty = Scale::of(&crate::tui::weather::app::tests::forecast(0));
    assert_eq!((empty.lowest, empty.highest), (0.0, 0.0));
}

#[test]
fn a_band_has_3_days_and_a_narrow_pane_fewer() {
    assert_eq!(days_per_band(CHART_X + 50, 12), 3);
    assert_eq!(
        days_per_band(CHART_X + 4 * 29 - 2, 12),
        3,
        "a 4th day needs 28 columns"
    );
    assert_eq!(days_per_band(CHART_X + 49, 12), 2);
    assert_eq!(days_per_band(CHART_X + 33, 12), 2);
    assert_eq!(days_per_band(CHART_X + 32, 12), 1);
    assert_eq!(days_per_band(0, 12), 1, "one day at least");
    assert_eq!(days_per_band(200, 2), 2, "2 days take the whole width");
    assert_eq!(days_per_band(200, 0), 1);
}

#[test]
fn a_wide_pane_has_4_or_5_days_of_28_columns() {
    assert_eq!(days_per_band(CHART_X + 4 * 29 - 1, 12), 4);
    assert_eq!(days_per_band(CHART_X + 5 * 29 - 2, 12), 4);
    assert_eq!(days_per_band(CHART_X + 5 * 29 - 1, 12), 5);
    assert_eq!(days_per_band(400, 12), 5, "never more than 5");
    assert_eq!(days_per_band(400, 4), 4, "4 days take the whole width");
}

#[test]
fn the_rows_grow_with_the_height_of_the_pane() {
    let rows = |second_heading, rule, chart, wind| Rows {
        second_heading,
        rule,
        chart,
        wind,
    };
    assert_eq!(
        Rows::fit(3),
        rows(false, false, 3, false),
        "the pane cuts it"
    );
    assert_eq!(Rows::fit(6), rows(false, false, 3, false));
    assert_eq!(Rows::fit(9), rows(false, false, 6, false));
    assert_eq!(Rows::fit(10), rows(false, false, 6, true));
    assert_eq!(Rows::fit(11), rows(true, false, 6, true));
    assert_eq!(Rows::fit(12), rows(true, true, 6, true));
    assert_eq!(Rows::fit(20), rows(true, true, 14, true));
    assert_eq!(
        Rows::fit(45),
        rows(true, true, 39, true),
        "the chart takes all other rows"
    );
}

#[test]
fn the_chart_rows_split_60_40_with_three_rules_from_10_rows() {
    let split = |chart| {
        let rows = Rows {
            second_heading: true,
            rule: true,
            chart,
            wind: true,
        };
        (rows.curve(), rows.spacer(), rows.bars())
    };
    assert_eq!(split(3), (2, false, 1), "the smallest chart");
    assert_eq!(split(4), (3, false, 1), "the curve first");
    assert_eq!(split(5), (4, false, 1));
    assert_eq!(split(6), (4, false, 2));
    assert_eq!(split(9), (6, false, 3));
    assert_eq!(split(10), (4, true, 3));
    assert_eq!(split(14), (7, true, 4));
    assert_eq!(split(39), (22, true, 14));
    for chart in 3..80 {
        let (curve, spacer, bars) = split(chart);
        assert_eq!(curve + 3 * usize::from(spacer) + bars, chart);
        assert!(curve > bars && bars >= 1, "{chart}");
        if chart >= 20 {
            let share = curve as f64 / (curve + bars) as f64;
            assert!((0.58..0.66).contains(&share), "{chart}: {share}");
        }
    }
}

#[test]
fn a_band_fills_the_height_of_the_pane() {
    let forecast = forecast(12);
    for height in [6, 11, 20, 30] {
        let rows = text_rows(&drawn(&view(&forecast, 0..3), WIDTH, height));
        let filled = rows.iter().filter(|row| !row.trim().is_empty()).count();
        assert_eq!(filled, usize::from(height), "{}", shown(&rows));
    }
}

#[test]
fn the_headings_centre_each_day_over_its_column() {
    let forecast = forecast(12);
    let rows = text_rows(&drawn(&view(&forecast, 3..6), CHART_X + 3 * 40 + 2, 11));
    let heading = &rows[0];
    for date in ["Sun 22 Nov", "Mon 23 Nov", "Tue 24 Nov"] {
        assert!(heading.contains(date), "{}", shown(&rows));
    }
    assert!(heading.contains("▲8° ▼5°  3.6 mm"), "{}", shown(&rows));
    let first = heading.find("Sun 22 Nov").unwrap();
    assert!((7..17).contains(&first), "{first}: {heading}");
    assert_eq!(
        rows[1].matches("↙ 23—45 km/h").count(),
        3,
        "{}",
        shown(&rows)
    );
    let mut one = view(&forecast, 3..4);
    one.band_days = 1;
    let rows = text_rows(&drawn(&one, CHART_X + 70, 11));
    assert_eq!(
        rows[1].trim(),
        "↙ 23—45 km/h",
        "only the day values, no condition, UV, sunshine or moon: {}",
        shown(&rows)
    );
}

#[test]
fn the_weather_heading_names_the_snow_and_drops_the_missing_values() {
    let mut forecast = forecast(12);
    forecast.days[3].snowfall_sum = Some(2.63);
    let mut one = view(&forecast, 3..4);
    one.band_days = 1;
    let rows = text_rows(&drawn(&one, CHART_X + 70, 11));
    assert!(
        rows[1].contains("↙ 23—45 km/h  2.6 cm snow"),
        "{}",
        shown(&rows)
    );
    forecast.days[3].wind_gusts_max = None;
    let mut one = view(&forecast, 3..4);
    one.band_days = 1;
    let rows = text_rows(&drawn(&one, CHART_X + 70, 11));
    assert!(
        rows[1].contains("↙ 23 km/h  2.6 cm snow"),
        "{}",
        shown(&rows)
    );
}

/// The Nerd Font glyphs of a row: the weather icons.
fn glyphs(row: &str) -> usize {
    row.chars()
        .filter(|cell| ('\u{e000}'..='\u{f8ff}').contains(cell))
        .count()
}

#[test]
fn a_narrow_day_column_drops_the_rain_sum_then_the_icon_then_the_temperatures() {
    let forecast = forecast(12);
    // 20 columns for each day, 18 of them for the text: only the date fits.
    let rows = text_rows(&drawn(&view(&forecast, 0..3), WIDTH, 11));
    assert!(rows[0].contains("Thu 19 Nov"), "{}", shown(&rows));
    assert!(!rows[0].contains('▲'), "{}", shown(&rows));
    // 24 columns, 22 for the text: `Sat 21 Nov  ⛅  ▲9° ▼6°` fits, but the other days do not.
    // All days drop the icon and keep the temperatures.
    let rows = text_rows(&drawn(&view(&forecast, 0..3), CHART_X + 3 * 24 + 2, 11));
    assert!(rows[0].contains("Thu 19 Nov  ▲11° ▼8°"), "{}", shown(&rows));
    assert_eq!(rows[0].matches('▲').count(), 3, "{}", shown(&rows));
    assert_eq!(glyphs(&rows[0]), 0, "{}", shown(&rows));
    // 25 columns, 23 for the text: the icons come back, the rain sums do not fit.
    let rows = text_rows(&drawn(&view(&forecast, 0..3), CHART_X + 3 * 25 + 2, 11));
    assert_eq!(rows[0].matches('▲').count(), 3, "{}", shown(&rows));
    assert_eq!(glyphs(&rows[0]), 3, "{}", shown(&rows));
    assert!(!rows[0].contains("mm"), "{}", shown(&rows));
    let mut one = view(&forecast, 0..1);
    one.band_days = 1;
    let rows = text_rows(&drawn(&one, CHART_X + 8, 11));
    assert!(rows[0].contains("Thu 19…"), "{}", shown(&rows));
}

#[test]
fn a_full_heading_keeps_a_blank_cell_on_each_side_of_the_midnight_line() {
    let forecast = forecast(12);
    // 25 columns for each day, 23 of them for the text: `Thu 19 Nov  ⛅  ▲11° ▼8°` fills them.
    let buffer = drawn(&view(&forecast, 0..3), CHART_X + 3 * 25 + 2, 11);
    let rows = text_rows(&buffer);
    let date: Vec<char> = chart_text(&buffer, 0).chars().collect();
    assert_eq!((date[25], date[51]), ('│', '│'), "{}", shown(&rows));
    for line in [25, 51] {
        assert_eq!(
            (date[line - 1], date[line + 1]),
            (' ', ' '),
            "{}",
            shown(&rows)
        );
    }
    assert_eq!(
        date[1],
        'T',
        "the text starts after one blank: {}",
        shown(&rows)
    );
    assert_ne!(
        date[23],
        ' ',
        "the text fills its columns: {}",
        shown(&rows)
    );
    assert_ne!(date[27], ' ', "{}", shown(&rows));
}

#[test]
fn a_last_band_with_fewer_days_keeps_the_width_of_each_day() {
    let forecast = forecast(10);
    let rows = text_rows(&drawn(&view(&forecast, 9..10), WIDTH, 11));
    assert!(rows[0].contains("Sat 28 Nov"), "{}", shown(&rows));
    let axis = &rows[10];
    assert!(!axis.contains('┊'), "one day has no midnight line: {axis}");
    let used = axis.trim_end().chars().count();
    assert!(used <= usize::from(CHART_X) + 20, "{}", shown(&rows));
}

#[test]
fn an_empty_band_or_pane_draws_nothing() {
    let forecast = forecast(3);
    let rows = text_rows(&drawn(&view(&forecast, 3..6), WIDTH, 11));
    assert!(rows.iter().all(|row| row.trim().is_empty()));
    let rows = text_rows(&drawn(&view(&forecast, 0..3), WIDTH, 0));
    assert!(rows.is_empty());
    let rows = text_rows(&drawn(&view(&forecast, 0..3), 5, 8));
    assert!(
        rows.iter().all(|row| !row.contains('┊')),
        "{}",
        shown(&rows)
    );
}
