//! The whole screen at the test sizes in both layouts: with forecasts, without a forecast,
//! without places, with the help box, and on tiny terminals.

use super::*;
use crate::tui::weather::app::tests::places;

#[test]
fn every_size_and_layout_shows_the_places_the_weather_and_the_rows() {
    for layout in LAYOUTS {
        for (width, height) in SIZES {
            let mut app = app_in(layout);
            let terminal = drawn(&mut app, width, height);
            let text = screen(&terminal);
            for part in [
                "Leipzig, Saxony",
                "+11°  ▲11 ▼8",
                "3.6mm 82%",
                "Talheim, Example",
                "51.3396, 12.3713",
                "★ Leipzig, Saxony · Germany",
                "Thu 19 Nov",
                "NOW",
                "Dawn ",
            ] {
                assert!(
                    text.contains(part),
                    "{part} at {width}x{height}{}",
                    shown(&terminal)
                );
            }
            // The bold title takes the room of the coordinates in a narrow pane.
            assert!(
                text.contains("51.34°N 12.37°E · 111 m") || width < 100,
                "{width}x{height}{}",
                shown(&terminal)
            );
            assert!(
                !text.contains("mm 40%"),
                "no label of the peak hour{}",
                shown(&terminal)
            );
            assert!(
                text.contains("\u{e36f} 0°"),
                "the frost glyph shows with the line of 0 °C{}",
                shown(&terminal)
            );
            assert!(
                !text.contains("Sun 22 Nov"),
                "3 days only{}",
                shown(&terminal)
            );
            assert!(
                text.contains("Fri 20 Nov"),
                "the narrow gutter leaves room for 2 days at 80 columns{}",
                shown(&terminal)
            );
            let bar = row_of(&terminal, height - 2);
            let mode = if width < 60 { " N " } else { " NORMAL " };
            assert!(bar.starts_with(mode), "{bar}");
            assert!(bar.ends_with("Thu 19 Nov 15:04 "), "{bar}");
        }
    }
}

#[test]
fn a_wide_screen_puts_the_panes_beside_each_other_and_a_narrow_one_stacks_them() {
    let mut app = app_in(FrameLayout::Maximal);
    drawn(&mut app, 80, 26);
    let layout = &app.mouse.layout;
    assert_eq!(layout.places, Rect::new(1, 1, 34, 22));
    assert_eq!(layout.weather.y, 1);
    assert_eq!(layout.weather.right(), 79);
    drawn(&mut app, 50, 30);
    let layout = &app.mouse.layout;
    assert_eq!(layout.places.width, 48);
    assert!(layout.weather.y > layout.places.bottom());
}

#[test]
fn the_minimal_layout_has_a_line_and_no_boxes() {
    let mut app = app_in(FrameLayout::Minimal);
    let terminal = drawn(&mut app, 80, 26);
    let text = screen(&terminal);
    assert!(!text.contains('╭'), "{}", shown(&terminal));
    assert!(!text.contains("Places"), "{}", shown(&terminal));
    let places = app.mouse.layout.places;
    assert_eq!(places.x, 0);
    assert_eq!(cell(&terminal, places.right(), 10).symbol(), "│");
    app.apply(Action::ToggleLayout);
    let terminal = drawn(&mut app, 80, 26);
    assert!(row_of(&terminal, 0).starts_with("╭─ Places "));
}

#[test]
fn before_the_first_fetch_the_entries_show_the_title_and_the_coordinates_only() {
    for layout in LAYOUTS {
        for (width, height) in SIZES {
            let mut app = App::new(places(), layout);
            let terminal = drawn(&mut app, width, height);
            let text = screen(&terminal);
            assert!(text.contains("no forecast yet"), "{}", shown(&terminal));
            assert!(text.contains("No forecast yet."), "{}", shown(&terminal));
            assert!(
                !text.contains('°') || text.contains("°N"),
                "{}",
                shown(&terminal)
            );
            assert!(!text.contains("mm"), "{}", shown(&terminal));
            assert!(!text.contains("days 1"), "{}", shown(&terminal));
            assert!(text.contains("51.3396, 12.3713"), "{}", shown(&terminal));
            assert!(!text.contains("Dawn "), "no sun row: {}", shown(&terminal));
            assert!(row_of(&terminal, height - 1).trim().is_empty());
        }
    }
}

#[test]
fn without_places_the_weather_pane_says_how_to_add_one() {
    for layout in LAYOUTS {
        let mut app = App::new(Vec::new(), layout);
        let terminal = drawn(&mut app, 120, 40);
        let text = screen(&terminal);
        assert!(text.contains("No places yet."), "{}", shown(&terminal));
        assert!(
            row_of(&terminal, 39).trim().is_empty(),
            "an empty message row"
        );
    }
}

#[test]
fn the_help_box_covers_the_panes_at_every_size() {
    for layout in LAYOUTS {
        for (width, height) in SIZES {
            let mut app = app_in(layout);
            app.apply(Action::Help);
            assert_eq!(app.mode(), Mode::Help);
            let terminal = drawn(&mut app, width, height);
            let text = screen(&terminal);
            assert!(text.contains("Weather keys"), "{}", shown(&terminal));
            assert!(
                text.contains("Open-Meteo, CC BY 4.0"),
                "{}",
                shown(&terminal)
            );
            let mode = if width < 60 { " H " } else { " HELP " };
            assert!(row_of(&terminal, height - 2).starts_with(mode));
        }
    }
}

#[test]
fn a_tiny_terminal_draws_without_a_panic() {
    for layout in LAYOUTS {
        let mut app = app_in(layout);
        for (width, height) in [(1, 1), (10, 3), (20, 6), (40, 8), (30, 4)] {
            drawn(&mut app, width, height);
        }
        let mut empty = App::new(Vec::new(), layout);
        drawn(&mut empty, 2, 2);
    }
}

#[test]
fn the_pane_without_the_focus_dims() {
    let mut app = app_in(FrameLayout::Maximal);
    let terminal = drawn(&mut app, 80, 26);
    let weather = app.mouse.layout.weather;
    let dim = |terminal: &Terminal<TestBackend>, x, y| {
        cell(terminal, x, y)
            .modifier
            .contains(ratatui::style::Modifier::DIM)
    };
    assert!(dim(&terminal, weather.x + 2, weather.y + 2));
    assert!(!dim(&terminal, 5, 1));
    assert_eq!(cell(&terminal, 0, 0).fg, frame::accent(), "the focused box");
    app.apply(Action::Right);
    let terminal = drawn(&mut app, 80, 26);
    assert!(!dim(&terminal, weather.x + 2, weather.y + 2));
    assert!(dim(&terminal, 5, 1));
    assert_eq!(cell(&terminal, weather.x - 1, 0).fg, frame::accent());
}
