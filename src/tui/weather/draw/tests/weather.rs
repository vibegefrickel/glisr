//! The weather pane: the title, the header, the rule, the band of days and its scroll.

use super::*;
use ratatui::style::{Color, Modifier};

use crate::tui::weather::app::tests::{forecast, place};

#[test]
fn the_box_title_is_weather_and_the_header_names_the_place() {
    let mut app = app_in(FrameLayout::Maximal);
    let terminal = drawn(&mut app, 120, 40);
    let weather = app.mouse.layout.weather;
    assert!(
        row_of(&terminal, 0).contains("╭─ Weather ─"),
        "{}",
        shown(&terminal)
    );
    assert!(row_of(&terminal, 1).contains(" ★ Leipzig, Saxony · Germany · "));
    app.apply(Action::Down);
    let terminal = drawn(&mut app, 120, 40);
    assert!(row_of(&terminal, 0).contains("╭─ Weather ─"));
    assert!(row_of(&terminal, 1).contains(" Talheim, Example Region · Germany · "));
    app.apply(Action::Last);
    let terminal = drawn(&mut app, 120, 40);
    let header = row_of(&terminal, 1);
    assert!(header.contains(" 53.5507, 9.9930 · "), "{header}");
    assert_eq!(weather.x, 37);
}

#[test]
fn the_header_has_4_rows_beside_the_glyph_and_the_sun_row_last() {
    let mut app = app_in(FrameLayout::Maximal);
    let terminal = drawn(&mut app, 120, 40);
    let weather = app.mouse.layout.weather;
    let row = |y| row_of(&terminal, y);
    assert_eq!(cell(&terminal, weather.x + 1, 2).symbol(), "\u{e318}");
    assert!(
        row(1).contains(
            " ★ Leipzig, Saxony · Germany · 51.34°N 12.37°E · 111 m · updated 4 minutes ago "
        ),
        "{}",
        shown(&terminal)
    );
    assert!(
        row(2).contains(" Slight rain · +11°C · feels like +8°C · ↙ 15—40 km/h · 78% humidity"),
        "{}",
        shown(&terminal)
    );
    assert!(
        row(3).contains("    3.6 mm 82% · UV 2 · 6.2 h sun · 0 °C at 1400 m "),
        "{}",
        shown(&terminal)
    );
    assert!(
        row(4).contains("    Dawn 06:55 · \u{e34c}  07:34 · Zenith 11:56 · "),
        "{}",
        shown(&terminal)
    );
    let rule = row(5);
    assert!(rule.contains("├──"), "{rule}");
    assert!(rule.ends_with("┤"), "{rule}");
    assert!(row(6).contains("Thu 19 Nov"), "{}", shown(&terminal));
}

#[test]
fn the_header_has_the_bold_title_at_the_start_of_its_first_row() {
    let mut app = app_in(FrameLayout::Minimal);
    let terminal = drawn(&mut app, 120, 40);
    let weather = app.mouse.layout.weather;
    let row = |y| {
        row_of(&terminal, y)
            .chars()
            .skip(usize::from(weather.x))
            .collect::<String>()
    };
    assert!(
        row(0).starts_with("    ★ Leipzig, Saxony · Germany · 51.34°N 12.37°E · 111 m"),
        "{}",
        row(0)
    );
    let title = cell(&terminal, weather.x + 4, 0);
    assert!(title.modifier.contains(Modifier::BOLD));
    let coordinates = cell(&terminal, weather.x + 4 + 30, 0);
    assert!(
        !coordinates.modifier.contains(Modifier::BOLD),
        "{coordinates:?}"
    );
    assert!(
        row(1).contains(" Slight rain · +11°C · feels like"),
        "{}",
        row(1)
    );
    assert!(
        !cell(&terminal, weather.x + 6, 1)
            .modifier
            .contains(Modifier::BOLD)
    );
    assert!(
        row(2).starts_with("    3.6 mm 82% · UV 2 · 6.2 h sun"),
        "{}",
        row(2)
    );
    assert!(row(3).starts_with("    Dawn 06:55"), "{}", row(3));
    assert!(row(4).starts_with("──────"), "{}", row(4));
    assert!(row(5).contains("Thu 19 Nov"), "{}", row(5));
    assert_ne!(cell(&terminal, weather.x, 4).symbol(), "├");
}

#[test]
fn a_narrow_minimal_header_drops_the_weather_after_the_title() {
    let mut app = app_in(FrameLayout::Minimal);
    let terminal = drawn(&mut app, 80, 26);
    let weather = app.mouse.layout.weather;
    let row = |y| {
        row_of(&terminal, y)
            .chars()
            .skip(usize::from(weather.x))
            .collect::<String>()
    };
    assert!(
        row(0).starts_with("    ★ Leipzig, Saxony · Germany"),
        "{}",
        shown(&terminal)
    );
    assert!(!row(0).contains('…'), "whole parts drop: {}", row(0));
    assert!(
        cell(&terminal, weather.x + 4, 0)
            .modifier
            .contains(Modifier::BOLD)
    );
    assert!(row(2).starts_with("    3.6 mm 82%"), "{}", shown(&terminal));
    assert!(row(3).starts_with("    Dawn 06:55"), "{}", shown(&terminal));
}

#[test]
fn a_small_pane_keeps_a_short_header() {
    for layout in LAYOUTS {
        let mut app = app_in(layout);
        // 10 rows leave fewer than 11 rows for the weather pane.
        let terminal = drawn(&mut app, 120, 10);
        let weather = app.mouse.layout.weather;
        let rows: Vec<String> = (weather.y..weather.bottom())
            .map(|y| row_of(&terminal, y))
            .collect();
        let short = rows
            .iter()
            .position(|row| row.contains("Slight rain · +11°C · 3.6 mm 82% · ↙ 15—40 km/h"))
            .unwrap_or_else(|| panic!("{}", shown(&terminal)));
        assert_eq!(short, 1, "{}", shown(&terminal));
        assert!(rows[0].contains(" ★ Leipzig, Saxony · Germany"));
        assert!(rows[short].contains("updated 4 minutes ago"));
        assert!(rows[short + 1].contains("───"), "{}", shown(&terminal));
        assert!(!screen(&terminal).contains("Dawn"), "{}", shown(&terminal));
    }
}

#[test]
fn a_narrow_pane_cuts_the_header_rows_by_whole_parts() {
    let mut app = app_in(FrameLayout::Maximal);
    // 50 columns stack the panes, and the weather pane is 48 columns wide.
    let terminal = drawn(&mut app, 50, 30);
    let weather = app.mouse.layout.weather;
    let first = row_of(&terminal, weather.y + 1);
    assert!(
        first.contains("Slight rain · +11°C · feels like +8°C ") && !first.contains('↙'),
        "{}",
        shown(&terminal)
    );
    let sun = row_of(&terminal, weather.y + 3);
    assert!(
        sun.contains("Dawn 06:55 · \u{e34c}  07:34 · Zenith 11:56 "),
        "{sun}"
    );
    assert!(
        !sun.contains('…') && !first.contains('…') && !row_of(&terminal, weather.y).contains('…'),
        "whole parts drop: {sun}"
    );
}

#[test]
fn one_band_of_3_days_follows_the_rule_and_scrolls_by_band() {
    let mut app = app_in(FrameLayout::Maximal);
    let terminal = drawn(&mut app, 120, 40);
    let heading = row_of(&terminal, 6);
    for date in ["Thu 19 Nov", "Fri 20 Nov", "Sat 21 Nov"] {
        assert!(heading.contains(date), "{}", shown(&terminal));
    }
    assert_eq!((app.band_range(), app.days_total), (0..3, 12));
    app.apply(Action::Right);
    let status = |app: &mut App, action| {
        app.apply(action);
        let terminal = drawn(app, 120, 40);
        (row_of(&terminal, 6), app.band_range())
    };
    let (heading, range) = status(&mut app, Action::Down);
    assert!(heading.contains("Sun 22 Nov") && heading.contains("Tue 24 Nov"));
    assert_eq!(range, 3..6);
    let (heading, range) = status(&mut app, Action::Last);
    assert!(heading.contains("Sat 28 Nov") && heading.contains("Mon 30 Nov"));
    assert_eq!(range, 9..12);
    assert_eq!(status(&mut app, Action::Up).1, 6..9);
    assert_eq!(status(&mut app, Action::First).1, 0..3);
}

/// The cells of the inner weather pane whose symbol is `symbol`.
fn cells_with<'a>(
    terminal: &'a Terminal<TestBackend>,
    weather: Rect,
    symbol: &'a str,
) -> impl Iterator<Item = Cell> + 'a {
    weather
        .positions()
        .map(|position| cell(terminal, position.x, position.y))
        .filter(move |cell| cell.symbol() == symbol)
}

#[test]
fn the_band_fills_the_pane_at_every_size() {
    for (width, height, days) in [(120, 51, 3), (120, 40, 3), (80, 26, 2), (50, 30, 2)] {
        let mut app = app_in(FrameLayout::Maximal);
        let terminal = drawn(&mut app, width, height);
        let weather = app.mouse.layout.weather;
        assert_eq!(app.band_range(), 0..days, "{width}x{height}");
        let axis = row_of(&terminal, weather.bottom() - 1);
        assert!(
            axis.contains("NOW"),
            "the band ends at the box{}",
            shown(&terminal)
        );
        let red = cells_with(&terminal, weather, "┃")
            .filter(|cell| cell.fg == Color::Red && cell.modifier.contains(Modifier::BOLD))
            .count();
        assert!(red >= 4, "{width}x{height}: {red}{}", shown(&terminal));
        let colored = weather
            .positions()
            .map(|position| cell(&terminal, position.x, position.y))
            .filter(|cell| matches!(cell.fg, Color::Indexed(_)))
            .count();
        assert!(colored > 0, "{width}x{height}{}", shown(&terminal));
        let midnights = cells_with(&terminal, weather, "┊").count();
        assert_eq!(
            midnights > 0,
            days > 1,
            "{width}x{height}{}",
            shown(&terminal)
        );
    }
}

#[test]
fn a_tall_pane_gives_the_rows_to_the_curve() {
    let mut app = app_in(FrameLayout::Maximal);
    let terminal = drawn(&mut app, 120, 51);
    let weather = app.mouse.layout.weather;
    // A curve row has braille cells in the colors of the gradient. The ticks and the line of
    // 0 °C are braille too, but in `DarkGray` and in the dark blue of 0 °C.
    let freezing = Color::Indexed(crate::chart::colors::FREEZING);
    let braille = (weather.y..weather.bottom())
        .filter(|&y| {
            (weather.x..weather.right()).any(|x| {
                let cell = cell(&terminal, x, y);
                let is_braille = cell
                    .symbol()
                    .chars()
                    .all(|c| ('\u{2800}'..='\u{28ff}').contains(&c));
                is_braille && matches!(cell.fg, Color::Indexed(_)) && cell.fg != freezing
            })
        })
        .count();
    // 42 rows below the header of 4 rows: 2 headings, the rule, a curve of 20 rows, a divider,
    // icons, wind, a divider, 13 bar rows, the bottom rule and axis. The row of 0 °C shows only its line:
    // days 1 to 3 stay above 0 °C.
    assert_eq!(braille, 20 - 1, "{}", shown(&terminal));
    assert!(screen(&terminal).contains("+10°") || screen(&terminal).contains("+5°"));
}

#[test]
fn an_old_cache_starts_at_today() {
    let mut app = app_in(FrameLayout::Maximal);
    let id = app.selected_place().unwrap().id();
    for day in &mut app.forecasts.get_mut(&id).unwrap().days {
        day.date = day.date.yesterday().unwrap();
    }
    let terminal = drawn(&mut app, 120, 40);
    let text = screen(&terminal);
    assert!(!text.contains("Wed 18 Nov"), "{}", shown(&terminal));
    assert_eq!((app.band_range(), app.days_total), (0..3, 11));
}

#[test]
fn a_search_or_a_short_pane_keeps_the_band_on_the_screen() {
    let mut app = app_in(FrameLayout::Maximal);
    drawn(&mut app, 120, 40);
    app.apply(Action::Right);
    app.apply(Action::Down);
    drawn(&mut app, 120, 40);
    assert_eq!(app.band_range(), 3..6);
    app.search = Some(crate::tui::weather::app::Search {
        query: "Leipzig".to_owned(),
        hits: None,
        cursor: 0,
    });
    drawn(&mut app, 120, 40);
    app.search = None;
    // A pane too short for the rule under the header shows no band either.
    drawn(&mut app, 120, 4);
    drawn(&mut app, 120, 40);
    assert_eq!(app.band_range(), 3..6);
}

#[test]
fn a_forecast_without_today_starts_at_its_first_day() {
    let mut app = app_in(FrameLayout::Maximal);
    let id = app.selected_place().unwrap().id();
    for day in &mut app.forecasts.get_mut(&id).unwrap().days {
        day.date = day.date.tomorrow().unwrap();
    }
    let terminal = drawn(&mut app, 120, 40);
    assert!(screen(&terminal).contains("Fri 20 Nov"));
}

#[test]
fn a_forecast_that_ends_before_today_shows_no_old_day_as_today() {
    let mut app = app_in(FrameLayout::Maximal);
    let id = app.selected_place().unwrap().id();
    for day in &mut app.forecasts.get_mut(&id).unwrap().days {
        day.date = day.date.checked_sub(jiff::Span::new().days(30)).unwrap();
    }
    let terminal = drawn(&mut app, 120, 40);
    let text = screen(&terminal);
    assert!(
        text.contains("The forecast ends before today. Press r to fetch it again."),
        "{}",
        shown(&terminal)
    );
    assert_eq!(app.days_total, 0);
}

#[test]
fn an_unknown_zone_falls_back_to_the_offset_of_the_fetch() {
    let mut odd = forecast(1);
    odd.timezone = "Nowhere/Example".to_owned();
    let zone = crate::tui::weather::format::zone(&odd);
    assert_eq!(zone.to_offset(now()).seconds(), 3600);
    let mut app = App::new(
        vec![place("Talheim", None, 48.771, 9.882)],
        FrameLayout::Maximal,
    );
    app.merge_forecasts(vec![(app.places[0].id(), odd)]);
    let terminal = drawn(&mut app, 120, 40);
    assert!(
        screen(&terminal).contains("Dawn 06:58"),
        "{}",
        shown(&terminal)
    );
}

#[test]
fn the_headings_at_120x40_keep_a_blank_cell_on_each_side_of_the_midnight_line() {
    let mut app = app_in(FrameLayout::Maximal);
    let terminal = drawn(&mut app, 120, 40);
    let weather = app.mouse.layout.weather;
    let rows: Vec<(u16, Vec<char>)> = (weather.y..weather.bottom())
        .map(|y| (y, row_of(&terminal, y).chars().collect()))
        .collect();
    let (rule, _) = rows
        .iter()
        .find(|(_, row)| row.contains(&'┼'))
        .expect("the rule");
    let lines: Vec<usize> = rows[usize::from(rule - weather.y)]
        .1
        .iter()
        .enumerate()
        .filter(|&(x, &cell)| cell == '┼' && x > usize::from(weather.x))
        .map(|(x, _)| x)
        .collect();
    assert_eq!(lines.len(), 2, "{}", shown(&terminal));
    let headings = &rows[usize::from(rule - weather.y) - 2..usize::from(rule - weather.y)];
    for (y, row) in headings {
        for &x in &lines {
            assert_eq!(row[x], '│', "{y}{}", shown(&terminal));
            assert_eq!(
                (row[x - 1], row[x + 1]),
                (' ', ' '),
                "{y}{}",
                shown(&terminal)
            );
        }
    }
    // 23 cells for each day leave 21 for the text: the date heading drops the icon and keeps
    // the temperatures.
    let date: String = headings[0].1[usize::from(weather.x)..].iter().collect();
    for day in [
        "Thu 19 Nov  ▲11° ▼8°",
        "Fri 20 Nov  ▲10° ▼7°",
        "Sat 21 Nov  ▲9° ▼6°",
    ] {
        assert!(date.contains(day), "{}", shown(&terminal));
    }
    let icons = date
        .chars()
        .filter(|cell| ('\u{e000}'..='\u{f8ff}').contains(cell))
        .count();
    assert_eq!(icons, 0, "{}", shown(&terminal));
}

#[test]
fn every_size_has_the_header_of_4_rows_in_both_layouts() {
    for layout in LAYOUTS {
        for (width, height) in SIZES {
            let mut app = app_in(layout);
            let terminal = drawn(&mut app, width, height);
            let weather = app.mouse.layout.weather;
            let row = |offset| row_of(&terminal, weather.y + offset);
            let at = format!("{layout:?} {width}x{height}{}", shown(&terminal));
            assert!(row(0).contains(" ★ Leipzig, Saxony · Germany"), "{at}");
            if width >= 100 {
                assert!(row(0).contains("51.34°N 12.37°E"), "{at}");
            }
            assert!(row(1).contains(" Slight rain · +11°C"), "{at}");
            assert!(row(2).contains(" 3.6 mm 82%"), "{at}");
            assert!(row(3).contains("Dawn 06:55"), "{at}");
            assert!(row(4).contains("────"), "{at}");
            assert!(row(5).contains("Thu 19 Nov"), "{at}");
        }
    }
}

#[test]
fn a_wide_terminal_shows_4_and_then_5_days_in_a_band() {
    for (width, days) in [(178, 3), (179, 4), (220, 4), (221, 5), (284, 5)] {
        let mut app = app_in(FrameLayout::Maximal);
        let terminal = drawn(&mut app, width, 40);
        let bar = row_of(&terminal, 38);
        assert!(
            bar.contains(&format!("days 1–{days} of 12")),
            "{width}: {bar}"
        );
    }
}
