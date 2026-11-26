//! The glyph slot: each Nerd Font glyph has an empty cell after it, and the list entries take
//! their text column from the frame.

use ratatui::style::Color;

use super::*;
use crate::{
    meteo::codes::condition,
    tui::weather::{
        draw::icon::weather_icon,
        frame::{Glyph, Pictures, Shade},
    },
};

/// The Private Use Area, where the Nerd Font glyphs live.
fn is_glyph(symbol: &str) -> bool {
    symbol
        .chars()
        .any(|character| ('\u{e000}'..='\u{f8ff}').contains(&character))
}

/// Every glyph on the screen with the cell after it: that cell must be empty.
fn assert_free_slots(terminal: &Terminal<TestBackend>) -> usize {
    let buffer = terminal.backend().buffer();
    let mut glyphs = 0;
    for y in 0..buffer.area.height {
        for x in 0..buffer.area.width {
            if !is_glyph(buffer[(x, y)].symbol()) {
                continue;
            }
            glyphs += 1;
            if x + 1 < buffer.area.width {
                assert_eq!(
                    buffer[(x + 1, y)].symbol(),
                    " ",
                    "text starts after the glyph at {x},{y}{}",
                    shown(terminal)
                );
            }
        }
    }
    glyphs
}

#[test]
fn no_text_starts_in_the_cell_after_a_glyph() {
    for layout in LAYOUTS {
        for (width, height) in SIZES {
            let mut app = app_in(layout);
            let terminal = drawn(&mut app, width, height);
            let glyphs = assert_free_slots(&terminal);
            assert!(glyphs >= 4, "{glyphs} glyphs at {width}x{height}");
        }
    }
}

#[test]
fn the_entry_text_follows_the_frame_glyph_box() {
    let mut app = app_in(FrameLayout::Maximal);
    let without = app.places[0].id();
    app.forecasts.remove(&without);
    let terminal = drawn(&mut app, 80, 26);
    let places = app.mouse.layout.places;
    for (index, rect) in &app.mouse.layout.entries {
        let title = app.place_at(*index).unwrap().title();
        let has_forecast = app.forecast(app.place_at(*index).unwrap()).is_some();
        let offset = if has_forecast { 3 } else { 0 };
        let first_row = row_of(&terminal, rect.y);
        let text: String = first_row
            .chars()
            .skip(usize::from(places.x + offset))
            .collect();
        assert!(text.starts_with(&title), "{first_row:?} for {title}");
        let glyph = cell(&terminal, places.x, rect.y);
        assert_eq!(is_glyph(glyph.symbol()), has_forecast, "{title}");
        if has_forecast {
            assert_eq!(cell(&terminal, places.x + 1, rect.y).symbol(), " ");
            assert_eq!(cell(&terminal, places.x + 2, rect.y).symbol(), " ");
        }
    }
}

#[test]
fn a_current_weather_without_values_still_draws() {
    let mut app = app_in(FrameLayout::Maximal);
    let id = app.selected_place().unwrap().id();
    let current = &mut app.forecasts.get_mut(&id).unwrap().current;
    current.temperature = None;
    current.felt_temperature = None;
    current.humidity = None;
    current.weather_code = None;
    current.is_day = None;
    current.wind_speed = None;
    current.wind_direction = None;
    let terminal = drawn(&mut app, 80, 26);
    let rain = cell(&terminal, 1, 1);
    assert_eq!(rain.symbol(), "\u{e374}", "the unknown condition");
}

#[test]
fn the_current_weather_picks_the_glyph_of_the_entry() {
    let mut app = app_in(FrameLayout::Maximal);
    let id = app.selected_place().unwrap().id();
    app.forecasts.get_mut(&id).unwrap().current.is_day = Some(false);
    let terminal = drawn(&mut app, 80, 26);
    let rain = cell(&terminal, 1, 1);
    assert_eq!(
        rain.symbol(),
        "\u{e318}",
        "rain has one glyph by day and night"
    );
    let clear = app.forecasts.get_mut(&id).unwrap();
    clear.current.weather_code = Some(0);
    let terminal = drawn(&mut app, 80, 26);
    let night = cell(&terminal, 1, 1);
    assert_eq!(night.symbol(), "\u{e32b}", "the clear night");
    assert_eq!(night.fg, Color::Gray);
}

#[test]
fn the_icon_picture_gives_the_weather_glyph_and_its_tint() {
    let mut pictures = PictureCache::new(Start::without_kitty(), true);
    let mut icon = weather_icon(&mut pictures, Some((condition(0), true)));
    assert!(!icon.shows_pictures());
    assert_eq!(
        icon.glyph(Shade::Bright),
        Some(Glyph {
            symbol: '\u{e30d}',
            color: Color::Yellow,
        })
    );
    assert_eq!(icon.stand_in_size(Shade::Bright, 4, 2), None);

    let mut night = weather_icon(&mut pictures, Some((condition(0), false)));
    assert_eq!(
        night.glyph(Shade::Bright),
        Some(Glyph {
            symbol: '\u{e32b}',
            color: Color::Gray,
        })
    );

    let mut empty = weather_icon(&mut pictures, None);
    assert!(!empty.shows_pictures());
    assert_eq!(empty.glyph(Shade::Bright), None);
}
