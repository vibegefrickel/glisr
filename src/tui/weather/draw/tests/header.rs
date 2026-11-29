//! The header of the weather pane: the box title, the rows beside the glyph and the cuts of
//! the header in a narrow or a small pane.

use ratatui::style::Modifier;

use super::*;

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
        row(1).contains(" ★ Leipzig, Saxony · Germany · 51.34°N 12.37°E · 111 m "),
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
        assert!(
            !screen(&terminal).contains("updated"),
            "{}",
            shown(&terminal)
        );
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
