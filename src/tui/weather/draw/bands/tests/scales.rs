//! The split of the chart rows, the padded scales, the ticks at the midnight lines, the line of
//! 0 °C and the style of the headings.

use ratatui::style::{Color, Modifier};

use super::*;
use crate::{chart::rain, tui::weather::format};

/// A forecast of `days` days with `celsius` at every hour and no rain.
fn flat(days: usize, celsius: f64) -> Forecast {
    let mut forecast = forecast(days);
    for day in &mut forecast.days {
        for hour in &mut day.hours {
            hour.temperature = celsius;
            hour.precipitation = 0.0;
        }
        day.temperature_max = celsius;
        day.temperature_min = celsius;
    }
    forecast
}

/// The band of 3 days of `forecast` at the height 31: the headings, the rule, a curve of 14 rows
/// from the row 3, the dividers at the rows 17 and 20 around the icons and the wind, 8 bar rows
/// from the row 21, the bottom rule at 29 and the hour axis at 30.
fn tall(forecast: &Forecast) -> Buffer {
    drawn(&no_today(view(forecast, 0..3)), WIDTH, 31)
}

/// The cells around the first midnight line of the row `y`.
fn around_midnight(buffer: &Buffer, y: u16) -> String {
    chart_text(buffer, y).chars().skip(18).take(5).collect()
}

#[test]
fn the_chart_rows_split_60_40_with_a_divider_at_each_height() {
    let forecast = forecast(3);
    for height in [17, 20, 30, 45] {
        let rows = Rows::fit(height);
        let buffer = drawn(&no_today(view(&forecast, 0..3)), WIDTH, height);
        let text = text_rows(&buffer);
        let spacer = 3 + rows.curve();
        let is_braille = |y: usize| {
            text[y]
                .chars()
                .skip(GUTTER)
                .any(|cell| ('⠀'..='⣿').contains(&cell))
        };
        assert!(rows.spacer(), "{height}");
        assert!((3..spacer).all(is_braille), "{height}: {}", shown(&text));
        assert!(!is_braille(spacer), "{height}: {}", shown(&text));
        let chart: String = text[spacer].chars().skip(GUTTER).collect();
        assert!(
            chart.chars().all(|cell| matches!(cell, '─' | '┼')),
            "{chart}"
        );
        assert_eq!(chart.matches('┼').count(), 2, "{chart}");
        assert!(
            text[spacer].starts_with("──────┼─"),
            "the divider crosses the y-axis: {}",
            shown(&text)
        );
        let divider = &buffer[(CHART_X, u16::try_from(spacer).unwrap())];
        assert_eq!(divider.fg, Color::DarkGray, "the style of the rule");
        // The icons and the wind sit between the two dividers.
        assert_eq!(text[spacer + 3], text[spacer], "{height}: {}", shown(&text));
        assert!(
            text[spacer + 2].contains("↗20"),
            "{height}: {}",
            shown(&text)
        );
        let bottom = &text[spacer + 3 + rows.bars()];
        assert!(
            bottom.chars().any(|cell| ('▁'..='█').contains(&cell)),
            "{bottom}"
        );
        let share = rows.curve() as f64 / (rows.curve() + rows.bars()) as f64;
        assert!((0.55..0.7).contains(&share), "{height}: {share}");
    }
    let small = text_rows(&drawn(&no_today(view(&forecast, 0..3)), WIDTH, 11));
    assert!(!Rows::fit(11).spacer(), "no divider under 10 chart rows");
    assert!(!small.concat().contains('┼'), "{}", shown(&small));
    let top = rain::rounded_top(Scale::of(&forecast).rain, Rows::fit(11).bars());
    let label = format!("{:>6}│", format::millimetres(top));
    assert!(small[8].starts_with(&label), "{}", shown(&small));
}

#[test]
fn the_temperature_scale_has_1_degree_of_room_on_each_side() {
    let mut forecast = flat(3, 6.0);
    forecast.days[0].hours[0].temperature = 3.0;
    forecast.days[0].temperature_min = 3.0;
    forecast.days[1].hours[5].temperature = 9.0;
    forecast.days[1].temperature_max = 9.0;
    let scale = Scale::of(&forecast);
    assert_eq!((scale.lowest, scale.highest), (2.0, 10.0));
    let rows = text_rows(&tall(&forecast));
    assert!(rows[3].starts_with("  +10°│"), "{}", shown(&rows));
    assert!(rows[16].starts_with("   +2°│"), "{}", shown(&rows));
}

#[test]
fn the_rain_scale_has_1_mm_of_room_above_the_most_rain() {
    let dry = flat(3, 6.0);
    assert!((Scale::of(&dry).rain - 1.0).abs() < 1e-9);
    let rows = text_rows(&tall(&dry));
    assert!(rows[21].starts_with("  1 mm│"), "{}", shown(&rows));
    assert!(rows[25].starts_with("0.5 mm│"), "{}", shown(&rows));
    let mut wet = flat(3, 6.0);
    wet.days[1].hours[3].precipitation = 2.4;
    assert!((Scale::of(&wet).rain - 3.4).abs() < 1e-9);
    let rows = text_rows(&tall(&wet));
    assert!(rows[21].starts_with("  4 mm│"), "{}", shown(&rows));
    assert!(
        !rows.concat().contains("2.4 mm"),
        "no peak label: {}",
        shown(&rows)
    );
}

#[test]
fn the_labelled_rows_and_the_half_steps_tick_right_of_the_y_axis_and_each_midnight_line() {
    let buffer = tall(&flat(3, 5.0));
    let rows = text_rows(&buffer);
    // The scale 4 to 6 °C: labels on the curve rows 0, 6 and 13, half steps on 3 and 10.
    assert!(rows[3].starts_with("   +6°│▔⠀"), "{}", shown(&rows));
    assert!(rows[6].starts_with("      │⠉⠀"), "{}", shown(&rows));
    assert_eq!(around_midnight(&buffer, 3), "⠀⠀┊▔⠀", "{}", shown(&rows));
    assert_eq!(around_midnight(&buffer, 6), "⠀⠀┊⠉⠀", "{}", shown(&rows));
    assert_eq!(around_midnight(&buffer, 4), "⠀⠀┊⠀⠀", "no label");
    assert_eq!(
        around_midnight(&buffer, 9),
        "⠤⠤┊⠤⠤",
        "the curve covers the tick"
    );
    assert_eq!(around_midnight(&buffer, 13), "⠀⠀┊⠉⠀", "{}", shown(&rows));
    assert_eq!(around_midnight(&buffer, 16), "⠀⠀┊▔⠀", "{}", shown(&rows));
    assert_eq!(buffer[(CHART_X + 21, 3)].fg, Color::DarkGray);
    // The rain scale 0 to 1 mm: labels on the bar rows 0 and 4, a half step on 2.
    assert!(rows[21].starts_with("  1 mm│▔ "), "{}", shown(&rows));
    assert_eq!(around_midnight(&buffer, 21), "  ┊▔ ", "{}", shown(&rows));
    assert_eq!(around_midnight(&buffer, 23), "  ┊⠉ ", "{}", shown(&rows));
    assert_eq!(around_midnight(&buffer, 25), "  ┊▔ ", "{}", shown(&rows));
    assert_eq!(around_midnight(&buffer, 22), "  ┊  ", "no label");
    for y in [17, 20] {
        assert_eq!(
            around_midnight(&buffer, y),
            "──┼──",
            "the dividers cross the line"
        );
    }
}

#[test]
fn the_y_axis_runs_through_the_curve_the_icons_the_wind_and_the_bars() {
    let buffer = tall(&flat(3, 5.0));
    let rows = text_rows(&buffer);
    let axis = CHART_X - 1;
    // The rule at the row 2, the curve from the row 3, the dividers at 17 and 20 with the icons
    // and the wind between them, the bars to the row 28, the bottom rule at 29 and the hour axis
    // at 30.
    assert_eq!(buffer[(axis, 2)].symbol(), "┬", "{}", shown(&rows));
    for y in [17, 20] {
        assert_eq!(buffer[(axis, y)].symbol(), "┼", "{}", shown(&rows));
    }
    assert_eq!(buffer[(axis, 29)].symbol(), "┴", "{}", shown(&rows));
    assert_eq!(
        around_midnight(&buffer, 29),
        "──┼──",
        "the bottom rule crosses the line"
    );
    for y in (3..17).chain(18..20).chain(21..29) {
        let cell = &buffer[(axis, y)];
        assert_eq!(cell.symbol(), "│", "{y}: {}", shown(&rows));
        assert_eq!(cell.fg, Color::DarkGray, "{y}");
    }
    assert!(rows[19].contains("↗20"), "the wind: {}", shown(&rows));
    for y in [0, 1, 30] {
        assert_eq!(buffer[(axis, y)].symbol(), " ", "{y}: {}", shown(&rows));
    }
    for y in [2, 17, 20, 29] {
        assert!(
            rows[y].starts_with("──────"),
            "the rule spans the gutter: {}",
            shown(&rows)
        );
        assert_eq!(buffer[(0, u16::try_from(y).unwrap())].fg, Color::DarkGray);
    }
    let short = text_rows(&drawn(&no_today(view(&forecast(3), 0..3)), WIDTH, 11));
    let axis = usize::from(axis);
    let lined: Vec<usize> = (0..short.len())
        .filter(|&y| short[y].chars().nth(axis) == Some('│'))
        .collect();
    assert_eq!(
        lined,
        (2..10).collect::<Vec<_>>(),
        "the icons and the wind too: {}",
        shown(&short)
    );
}

#[test]
fn a_dark_blue_line_and_the_frost_glyph_mark_0_degrees() {
    let buffer = tall(&frost());
    let rows = text_rows(&buffer);
    // The scale -4 to 6 °C puts 0 °C on the curve row 8.
    assert!(rows[11].starts_with("  \u{e36f} 0°│"), "{}", shown(&rows));
    let freezing = Color::Indexed(colors::FREEZING);
    assert_eq!(buffer[(2, 11)].fg, freezing, "the glyph is dark blue");
    assert_eq!(
        buffer[(4, 11)].fg,
        Color::Reset,
        "the label keeps its color"
    );
    let line = chart_text(&buffer, 11);
    assert!(line.starts_with("⠉⠉⠉⠉⠉⠉"), "{line}");
    assert_eq!(buffer[(CHART_X, 11)].fg, freezing);
    let warm = tall(&flat(3, 5.0));
    let area = warm.area;
    let blue = (0..area.height)
        .flat_map(|y| (0..area.width).map(move |x| (x, y)))
        .filter(|&position| warm[position].fg == freezing)
        .count();
    assert_eq!(blue, 0, "a scale above 0 °C has no line");
}

/// A forecast of 3 days at 5 °C whose third day is at -3 °C, so the scale holds 0 °C.
fn frost() -> Forecast {
    let mut forecast = flat(3, 5.0);
    for hour in &mut forecast.days[2].hours {
        hour.temperature = -3.0;
    }
    forecast.days[2].temperature_max = -3.0;
    forecast.days[2].temperature_min = -3.0;
    forecast
}

#[test]
fn the_line_of_0_degrees_and_the_curve_keep_their_colors_before_the_current_time() {
    let buffer = drawn(&view(&frost(), 0..3), WIDTH, 31);
    let rows = text_rows(&buffer);
    let now = rows[11].chars().position(|cell| cell == '┃').unwrap();
    let now = u16::try_from(now).unwrap();
    assert!(now > CHART_X + 5, "{}", shown(&rows));
    let freezing = Color::Indexed(colors::FREEZING);
    for x in CHART_X..now {
        let cell = &buffer[(x, 11)];
        assert_eq!((cell.symbol(), cell.fg), ("⠉", freezing), "{x}");
    }
    assert_eq!(buffer[(2, 11)].fg, freezing, "the glyph keeps its blue");
    let data = &buffer[(CHART_X + 3, 9)];
    assert_eq!(
        data.fg,
        Color::Indexed(colors::temperature(5.0)),
        "the curve before it keeps its gradient"
    );
}

#[test]
fn the_frost_glyph_shows_whenever_the_line_shows() {
    // At the height 12, the scale -5 to 10 °C on 4 curve rows puts 0 °C one row above -5 °C.
    let buffer = drawn(&no_today(view(&frost(), 0..3)), WIDTH, 12);
    let rows = text_rows(&buffer);
    assert!(rows[3].starts_with("  +10°│"), "{}", shown(&rows));
    assert!(
        rows[5].starts_with("  \u{e36f} 0°│"),
        "0 °C takes the place of the bottom label: {}",
        shown(&rows)
    );
    assert!(rows[6].starts_with("      │"), "{}", shown(&rows));
    assert_eq!(buffer[(CHART_X, 5)].symbol(), "⠉");
}

#[test]
fn the_headings_read_as_a_header_with_a_bold_date_a_rule_and_solid_midnight_lines() {
    let forecast = forecast(3);
    let buffer = drawn(&no_today(view(&forecast, 0..3)), CHART_X + 3 * 40 + 2, 30);
    let rows = text_rows(&buffer);
    let heading: Vec<char> = rows[0].chars().collect();
    let column =
        |wanted: char| u16::try_from(heading.iter().position(|&cell| cell == wanted).unwrap());
    let start = column('T').unwrap();
    assert!(rows[0].contains("Thu 19 Nov"), "{}", shown(&rows));
    for offset in 0..10 {
        let cell = &buffer[(start + offset, 0)];
        assert!(cell.modifier.contains(Modifier::BOLD), "{offset}");
    }
    let maximum = &buffer[(column('▲').unwrap(), 0)];
    assert!(!maximum.modifier.contains(Modifier::BOLD), "only the date");
    let rule: Vec<char> = chart_text(&buffer, 2).chars().collect();
    assert_eq!(rule.len(), 122);
    for (column, &cell) in rule.iter().enumerate() {
        let expected = if column == 40 || column == 81 {
            '┼'
        } else {
            '─'
        };
        assert_eq!(cell, expected, "{column}: {}", shown(&rows));
    }
    assert_eq!(buffer[(CHART_X, 2)].fg, Color::DarkGray);
    for y in [0, 1] {
        let heading: Vec<char> = chart_text(&buffer, y).chars().collect();
        assert_eq!(
            (heading[40], heading[81]),
            ('│', '│'),
            "{y}: {}",
            shown(&rows)
        );
        assert_eq!(buffer[(CHART_X + 40, y)].fg, Color::DarkGray);
    }
    let curve: Vec<char> = chart_text(&buffer, 3).chars().collect();
    assert_eq!(
        (curve[40], curve[81]),
        ('┊', '┊'),
        "the chart keeps the dotted line"
    );
    let short = text_rows(&drawn(&no_today(view(&forecast, 0..3)), WIDTH, 11));
    assert!(!short.concat().contains('┼'), "a short band has no rule");
    assert!(short[0].contains('│'), "{}", shown(&short));
}

#[test]
fn a_label_its_tick_and_its_value_meet_at_the_top_edge_of_the_row() {
    // The scale -6 to 7 °C on a curve of 14 rows gives one row per degree: 4 °C sits at the top
    // edge of the curve row 3, 2 °C at the top edge of the row 5 and 0 °C of the row 7.
    let mut forecast = flat(3, 2.0);
    forecast.days[2].hours[6].temperature = 6.0;
    forecast.days[2].hours[12].temperature = -5.0;
    forecast.days[2].temperature_max = 6.0;
    forecast.days[2].temperature_min = -5.0;
    let buffer = tall(&forecast);
    let rows = text_rows(&buffer);
    assert!(
        rows[6].starts_with("   +4°│▔⠀"),
        "the tick: {}",
        shown(&rows)
    );
    assert!(rows[8].starts_with("   +2°│⠉⠉"), "{}", shown(&rows));
    let value = &buffer[(CHART_X, 8)];
    assert_eq!(
        value.fg,
        Color::Indexed(colors::temperature(2.0)),
        "the curve at 2 °C"
    );
    assert!(rows[10].starts_with("  \u{e36f} 0°│⠉"), "{}", shown(&rows));
    assert_eq!(buffer[(CHART_X, 10)].fg, Color::Indexed(colors::FREEZING));
}
