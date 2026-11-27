//! The red line of the current time, `NOW` in the axis and the same colors on both sides of it.

use ratatui::style::{Color, Modifier};

use super::*;
use crate::tui::weather::draw::bands::now::now_label;

/// The screen column of 15:04 on the first day: 72 hours on 60 chart columns, so 15.07 hours
/// fall on the column 12.
const NOW_X: u16 = CHART_X + 12;

/// Each row of a band at the height 11, from the top.
const CURVE: Range<u16> = 2..6;
const ICONS: u16 = 6;
const WIND: u16 = 7;
const BARS: Range<u16> = 8..10;
const AXIS: u16 = 10;

fn is_now(cell: &ratatui::buffer::Cell) -> bool {
    cell.fg == Color::Red && cell.modifier.contains(Modifier::BOLD)
}

#[test]
fn a_red_line_marks_the_current_time_through_the_charts() {
    let forecast = forecast(12);
    let buffer = drawn(&view(&forecast, 0..3), WIDTH, 11);
    let rows = text_rows(&buffer);
    for y in CURVE.chain(BARS) {
        let cell = &buffer[(NOW_X, y)];
        assert_eq!(cell.symbol(), "┃", "row {y}: {}", shown(&rows));
        assert!(is_now(cell), "row {y}");
    }
    for (x, letter) in (NOW_X - 1..).zip(["N", "O", "W"]) {
        let cell = &buffer[(x, AXIS)];
        assert_eq!(cell.symbol(), letter, "{}", shown(&rows));
        assert!(is_now(cell));
    }
    let first_day: String = chart_text(&buffer, AXIS).chars().take(20).collect();
    assert_eq!(
        first_day, "0    6     NOW 18   ",
        "the hour label 12 gives way"
    );
}

#[test]
fn a_cell_before_the_current_time_keeps_the_style_of_a_later_cell_of_the_same_value() {
    let mut forecast = forecast(12);
    for day in &mut forecast.days {
        for hour in &mut day.hours {
            hour.temperature = 5.0;
            hour.weather_code = 61;
        }
    }
    let buffer = drawn(&view(&forecast, 0..3), WIDTH, 11);
    let rows = text_rows(&buffer);
    // The same hour of the next day sits 20 chart columns and one midnight line further right.
    // The columns 0 and 1 have no ticks on the first day, and the hour label 12 gives way to `NOW`.
    for y in CURVE.chain([ICONS, WIND]).chain(BARS).chain([AXIS]) {
        for x in CHART_X + 2..NOW_X - 2 {
            let (past, future) = (&buffer[(x, y)], &buffer[(x + 21, y)]);
            assert_eq!(past.symbol(), future.symbol(), "{x}, {y}{}", shown(&rows));
            assert_eq!(past.style(), future.style(), "{x}, {y}{}", shown(&rows));
        }
    }
    let curve = &buffer[(CHART_X + 2, CURVE.start)];
    assert_ne!(curve.fg, Color::DarkGray, "the curve keeps its gradient");
    assert_eq!(
        buffer[(CHART_X + 2, BARS.end - 1)].fg,
        Color::Indexed(colors::rain(40.0)),
        "the bars keep their blue"
    );
}

#[test]
fn the_line_skips_the_headings_the_icons_and_the_wind() {
    let forecast = forecast(12);
    let mut band = view(&forecast, 0..3);
    band.now = jiff::civil::date(2026, 11, 19).at(16, 50, 0, 0);
    let wide = drawn(&band, CHART_X + 3 * 40 + 2, 11);
    let rows = text_rows(&wide);
    // 16.83 hours of 72 on 120 columns fall on the column 28, between two icons.
    assert!(!is_now(&wide[(CHART_X + 28, ICONS)]), "{}", shown(&rows));
    assert!(!is_now(&wide[(CHART_X + 28, WIND)]), "{}", shown(&rows));
    assert!(
        is_now(&wide[(CHART_X + 28, BARS.start)]),
        "{}",
        shown(&rows)
    );
    assert!(rows[0].contains("Thu 19 Nov"), "{}", shown(&rows));
    assert!(rows[1].contains("↙ 23—45 km/h"), "{}", shown(&rows));
    for y in [0, 1] {
        assert!(
            (0..wide.area.width).all(|x| !is_now(&wide[(x, y)])),
            "no line in the heading row {y}: {}",
            shown(&rows)
        );
    }
    let narrow = drawn(&view(&forecast, 0..3), WIDTH, 11);
    let rows = text_rows(&narrow);
    assert_ne!(narrow[(NOW_X, WIND)].symbol(), "┃", "{}", shown(&rows));
}

#[test]
fn the_line_moves_with_the_minutes() {
    let forecast = forecast(12);
    let mut band = view(&forecast, 0..3);
    band.now = jiff::civil::date(2026, 11, 19).at(0, 0, 0, 0);
    let buffer = drawn(&band, WIDTH, 11);
    assert!(
        is_now(&buffer[(CHART_X, 2)]),
        "midnight is the first column"
    );
    assert_eq!(chart_text(&buffer, AXIS).get(..3), Some("NOW"));
    band.now = jiff::civil::date(2026, 11, 21).at(23, 59, 0, 0);
    let buffer = drawn(&band, WIDTH, 11);
    assert!(is_now(&buffer[(CHART_X + 61, 2)]), "the last column");
    assert!(chart_text(&buffer, AXIS).trim_end().ends_with("NOW"));
}

#[test]
fn a_band_without_today_has_no_line() {
    let forecast = forecast(12);
    let buffer = drawn(&view(&forecast, 3..6), WIDTH, 11);
    let rows = text_rows(&buffer);
    assert!(
        !rows
            .iter()
            .any(|row| row.contains('┃') || row.contains("NOW"))
    );
    assert_ne!(buffer[(CHART_X + 3, 2)].fg, Color::DarkGray);
}

#[test]
fn now_takes_the_room_of_the_hour_labels_that_it_touches() {
    let cells = |text: &str| -> Vec<Cell> {
        text.chars()
            .map(|character| (character, Style::new()))
            .collect()
    };
    let text = |cells: &[Cell]| cells.iter().map(|cell| cell.0).collect::<String>();
    let mut axis = cells("12 15 18");
    now_label(&mut axis, 4);
    assert_eq!(text(&axis), "12 NOW  ");
    let mut axis = cells("0   6   12┊0");
    now_label(&mut axis, 1);
    assert_eq!(text(&axis), "NOW 6   12┊0");
    let mut axis = cells("0   6   12┊0");
    now_label(&mut axis, 11);
    assert_eq!(text(&axis), "0   6    NOW", "the label stays in the band");
    let mut axis = cells("12");
    now_label(&mut axis, 0);
    assert_eq!(text(&axis), "12", "no room");
}

#[test]
fn the_line_crosses_only_the_charts_and_the_bottom_rule() {
    let forecast = forecast(12);
    let buffer = drawn(&view(&forecast, 0..3), WIDTH, 31);
    let rows = text_rows(&buffer);
    // The rule at the row 2, the dividers at 17 and 20, the bottom rule at 29.
    for y in [2, 17, 20] {
        let cell = &buffer[(NOW_X, y)];
        assert_eq!(cell.symbol(), "─", "row {y}: {}", shown(&rows));
        assert!(!is_now(cell), "row {y}");
    }
    for y in [0, 1, 2, 17, 18, 19, 20] {
        assert!(
            (0..buffer.area.width).all(|x| !is_now(&buffer[(x, y)])),
            "no line in the headings, at the rules or between the dividers, row {y}: {}",
            shown(&rows)
        );
    }
    for y in [3, 16, 21, 29] {
        assert!(is_now(&buffer[(NOW_X, y)]), "row {y}: {}", shown(&rows));
    }
}
