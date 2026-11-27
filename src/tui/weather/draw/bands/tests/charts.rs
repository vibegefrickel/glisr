//! The curve over the whole band, the midnight lines, the colors and the labels in the gutter.

use ratatui::style::Color;
use tuilibr::cells;

use super::*;
use crate::{
    chart::{braille, rain},
    tui::weather::format,
};

/// The scale of the band of `values` on a curve `rows` rows high: 1 °C of room on each side,
/// rounded out to the steps of the labels.
fn band_range(values: &[f64], rows: usize) -> braille::Range {
    braille::Range {
        lowest: values.iter().copied().fold(f64::INFINITY, f64::min) - 1.0,
        highest: values.iter().copied().fold(f64::NEG_INFINITY, f64::max) + 1.0,
    }
    .rounded(rows)
}

/// The braille rows of one curve over all `values`, `day_width` columns for each day, with a
/// midnight line before each day after the first.
fn one_curve(values: &[f64], days: usize, day_width: usize, rows: usize) -> Vec<String> {
    let range = band_range(values, rows);
    braille::curve(values, range, days * day_width, rows)
        .into_iter()
        .map(|row| {
            let cells: Vec<char> = row.chars().collect();
            cells
                .chunks(day_width)
                .map(|day| day.iter().collect::<String>())
                .collect::<Vec<_>>()
                .join("┊")
        })
        .collect()
}

/// The chart text of the row `y` with the ticks and the line of 0 °C turned back into blank
/// braille cells, so the text compares with the plain curve. The ticks are `DarkGray` and the
/// line of 0 °C is dark blue, so their top dots do not mix with the top dots of the curve.
fn curve_text(buffer: &Buffer, y: u16) -> String {
    let marks = [Color::DarkGray, Color::Indexed(colors::FREEZING)];
    (CHART_X..buffer.area.width)
        .map(|x| &buffer[(x, y)])
        .map(|cell| match cell.symbol() {
            "▔" | "⠉" if marks.contains(&cell.fg) => "⠀",
            symbol => symbol,
        })
        .collect()
}

#[test]
fn the_curve_runs_on_over_2_days_with_a_midnight_line() {
    let forecast = rising(2, 0.0);
    let mut band = no_today(view(&forecast, 0..2));
    band.band_days = 2;
    // 7 gutter columns, 2 days of 24 columns and one midnight line.
    let buffer = drawn(&band, CHART_X + 49, 11);
    let values: Vec<f64> = (0..48).map(f64::from).collect();
    let rows = text_rows(&buffer);
    for (row, expected) in one_curve(&values, 2, 24, 4).iter().enumerate() {
        assert_eq!(
            &curve_text(&buffer, 2 + cells::to_u16(row)),
            expected,
            "{}",
            shown(&rows)
        );
    }
}

#[test]
fn the_curve_runs_on_over_3_days_with_two_midnight_lines() {
    let forecast = rising(3, -20.0);
    let buffer = drawn(&no_today(view(&forecast, 0..3)), WIDTH, 11);
    let values: Vec<f64> = (0..72).map(|hour| f64::from(hour) - 20.0).collect();
    let rows = text_rows(&buffer);
    for (row, expected) in one_curve(&values, 3, 20, 4).iter().enumerate() {
        assert_eq!(
            &curve_text(&buffer, 2 + cells::to_u16(row)),
            expected,
            "{}",
            shown(&rows)
        );
    }
    for y in 2..11 {
        let text: Vec<char> = chart_text(&buffer, y).chars().collect();
        assert_eq!(
            (text[20], text[41]),
            ('┊', '┊'),
            "row {y}: {}",
            shown(&rows)
        );
        let line = buffer[(CHART_X + 20, y)].style();
        assert_eq!(line.fg, Some(Color::DarkGray), "the midnight line is dim");
    }
}

#[test]
fn each_braille_cell_takes_the_color_of_its_temperature() {
    let forecast = rising(3, -20.0);
    let buffer = drawn(&no_today(view(&forecast, 0..3)), WIDTH, 11);
    let values: Vec<f64> = (0..72).map(|hour| f64::from(hour) - 20.0).collect();
    let expected = braille::column_values(&values, 60);
    let mut seen = Vec::new();
    for (column, value) in expected.iter().enumerate() {
        let x = CHART_X + cells::to_u16(column + column / 20);
        let index = colors::temperature(*value);
        for y in 2..6 {
            let cell = &buffer[(x, y)];
            if !matches!(cell.symbol(), "▔" | "⠉") {
                assert_eq!(cell.fg, Color::Indexed(index), "{column}, {y}");
            }
        }
        if seen.last() != Some(&index) {
            seen.push(index);
        }
    }
    assert_eq!(seen.first(), Some(&21), "blue below -10 °C");
    assert_eq!(seen.last(), Some(&196), "red at 30 °C and more");
    assert_eq!(seen.len(), colors::TEMPERATURE_STEPS.len(), "{seen:?}");
}

#[test]
fn the_gutter_labels_the_scale_right_aligned_with_padding() {
    let forecast = rising(3, -20.0);
    let buffer = drawn(&no_today(view(&forecast, 0..3)), WIDTH, 20);
    let rows = text_rows(&buffer);
    let values: Vec<f64> = (0..72).map(|hour| f64::from(hour) - 20.0).collect();
    // 20 rows: the two headings, the rule and a curve of 7 rows from the row 3.
    let labels = braille::scale_labels(band_range(&values, 7), 7);
    assert_eq!(labels.len(), 3, "{labels:?}");
    for (row, value) in labels.into_iter().filter(|label| label.1.abs() > 0.5) {
        let label = format::temperature(value);
        let gutter: String = rows[3 + row].chars().take(GUTTER).collect();
        assert_eq!(gutter, format!("{label:>6}│"), "{}", shown(&rows));
    }
    assert!(rows[3].starts_with("  +60°│"), "{}", shown(&rows));
    assert!(rows[9].starts_with("  -40°│"), "{}", shown(&rows));
}

#[test]
fn the_bars_take_the_blue_of_their_probability_and_the_scale_is_light_blue() {
    let mut forecast = forecast(3);
    let rain = [
        (0.1, Some(10)),
        (0.5, None),
        (2.0, Some(65)),
        (12.0, Some(90)),
    ];
    for (hour, (amount, probability)) in forecast.days[1].hours.iter_mut().zip(rain) {
        hour.precipitation = amount;
        hour.precipitation_probability = probability;
    }
    let buffer = drawn(&no_today(view(&forecast, 0..3)), WIDTH, 11);
    let rows = text_rows(&buffer);
    let top = rain::rounded_top(Scale::of(&forecast).rain, 2);
    let gutter: String = rows[8].chars().take(GUTTER).collect();
    assert_eq!(gutter, format!("{:>6}│", format::millimetres(top)));
    assert_eq!(buffer[(5, 8)].fg, Color::Indexed(colors::RAIN_LABEL));
    assert_eq!(
        colors::RAIN_LABEL,
        75,
        "a light blue, readable on a dark background"
    );
    let text = shown(&rows);
    assert!(
        !text.contains("12.0 mm"),
        "no label of the peak hour: {text}"
    );
    let probabilities: Vec<f64> = forecast
        .days
        .iter()
        .flat_map(|day| &day.hours)
        .map(|hour| f64::from(hour.precipitation_probability.unwrap_or(0)))
        .collect();
    for (column, value) in rain::column_values(&probabilities, 60)
        .into_iter()
        .enumerate()
    {
        let x = CHART_X + cells::to_u16(column + column / 20);
        assert_eq!(
            buffer[(x, 9)].fg,
            Color::Indexed(colors::rain(value)),
            "{column}"
        );
    }
    // The column 22 holds the hour 27 of the band: 72 hours on 60 columns.
    let pure = buffer[(CHART_X + 23, 9)].clone();
    assert_eq!(pure.fg, Color::Indexed(21), "90 % is the pure blue");
    assert_eq!(pure.symbol(), "█", "the height is the amount");
    let light = buffer[(CHART_X + 21, 9)].clone();
    assert_eq!(light.fg, Color::Indexed(17), "10 % is the darkest blue");
}

#[test]
fn an_hour_with_snowfall_draws_its_bar_in_white() {
    let mut forecast = forecast(3);
    for hour in &mut forecast.days[1].hours[..4] {
        hour.precipitation = 2.0;
        hour.precipitation_probability = Some(90);
    }
    for hour in &mut forecast.days[1].hours[2..4] {
        hour.snowfall = Some(1.4);
    }
    forecast.days[1].hours[5].snowfall = None;
    let buffer = drawn(&no_today(view(&forecast, 0..3)), WIDTH, 11);
    let rows = text_rows(&buffer);
    // 72 hours on 60 columns: the column 21 holds the hours 25 and 26, the column 23 the
    // hours 27 and 28.
    let rain = buffer[(CHART_X + 21, 9)].clone();
    assert_eq!(rain.fg, Color::Indexed(21), "{}", shown(&rows));
    let snow = buffer[(CHART_X + 23, 9)].clone();
    assert_eq!(snow.fg, Color::Indexed(colors::SNOW), "{}", shown(&rows));
    assert_ne!(snow.symbol(), " ", "the bar shows");
}

#[test]
fn a_dry_band_shows_its_rain_scale_and_no_peak_label() {
    let mut forecast = forecast(3);
    for hour in forecast.days.iter_mut().flat_map(|day| &mut day.hours) {
        hour.precipitation = 0.0;
    }
    forecast.days[2].hours[5].precipitation_probability = Some(7);
    let rows = text_rows(&drawn(&no_today(view(&forecast, 0..3)), WIDTH, 11));
    let top = rain::rounded_top(Scale::of(&forecast).rain, 2);
    let gutter: String = rows[8].chars().take(GUTTER).collect();
    assert_eq!(gutter, format!("{:>6}│", format::millimetres(top)));
    let gutters: String = rows
        .iter()
        .map(|row| row.chars().take(GUTTER).collect::<String>())
        .collect();
    assert!(!gutters.contains('%'), "{}", shown(&rows));
    assert!(!gutters.contains("0.0 mm"), "{}", shown(&rows));
}

#[test]
fn the_icons_the_wind_and_the_axis_follow_the_slots_of_the_band() {
    let forecast = forecast(3);
    let wide = drawn(&no_today(view(&forecast, 0..3)), CHART_X + 3 * 40 + 2, 11);
    let rows = text_rows(&wide);
    let axis = chart_text(&wide, 10);
    assert!(
        axis.starts_with("0    3    6    9    12"),
        "{}",
        shown(&rows)
    );
    assert!(axis.contains("┊0    3"), "{}", shown(&rows));
    assert!(
        chart_text(&wide, 7).starts_with("↗20  ↗20"),
        "{}",
        shown(&rows)
    );
    let narrow = drawn(&no_today(view(&forecast, 0..3)), WIDTH, 11);
    let axis = chart_text(&narrow, 10);
    assert!(
        axis.starts_with("0    6    12   18   ┊0"),
        "{}",
        shown(&text_rows(&narrow))
    );
}

#[test]
fn a_day_of_25_hours_keeps_the_midnight_of_the_next_day() {
    let mut forecast = forecast(3);
    // The last Sunday of October repeats the hour from 02:00 to 03:00.
    let repeated = forecast.days[1].hours[2].clone();
    forecast.days[1].hours.insert(2, repeated);
    let buffer = drawn(&no_today(view(&forecast, 0..3)), WIDTH, 11);
    let rows = text_rows(&buffer);
    let lines = |y| -> Vec<usize> {
        let text: Vec<char> = chart_text(&buffer, y).chars().collect();
        let lines: Vec<usize> = (0..text.len()).filter(|&x| text[x] == '┊').collect();
        for &x in &lines {
            assert_eq!(
                text[x - 1],
                ' ',
                "no text runs into the line: {}",
                shown(&rows)
            );
        }
        lines
    };
    // 73 hours on 60 columns: the second day starts at the column 19.
    assert_eq!(lines(6), [19, 41], "{}", shown(&rows));
    for y in [7, 10] {
        assert_eq!(lines(y), [19, 41], "row {y}: {}", shown(&rows));
    }
    let axis = chart_text(&buffer, 10);
    let days: Vec<&str> = axis.split('┊').collect();
    assert_eq!(
        days[1].trim_end(),
        "0    5    11   17",
        "the cut label 23 gives way"
    );
    assert!(days[2].starts_with("0    6    12   18"), "{}", shown(&rows));
}

#[test]
fn a_short_band_with_heavy_rain_keeps_its_rain_label_in_the_gutter() {
    let mut forecast = forecast(3);
    forecast.days[1].hours[4].precipitation = 20.4;
    // 2 bar rows hold no step for 21.4 mm, so the top rounds up to a whole millimetre.
    let rows = text_rows(&drawn(&no_today(view(&forecast, 0..3)), WIDTH, 11));
    let gutter: String = rows[8].chars().take(GUTTER).collect();
    assert_eq!(gutter, " 22 mm│", "{}", shown(&rows));
    let gutters: String = rows
        .iter()
        .map(|row| row.chars().take(GUTTER).collect::<String>())
        .collect();
    assert!(!gutters.contains('…'), "no label is cut: {}", shown(&rows));
}
