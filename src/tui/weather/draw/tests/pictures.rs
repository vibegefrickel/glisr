//! The Phosphor weather pictures with the cache on a Kitty terminal of `tuilibr`: the picture
//! box of the place entries, the header picture of 4 rows and the glyph without pictures.

use ratatui::style::Color;
use tuilibr::icons::{Icon, IconKey, Look, Weight};
use tuilibr::terminal::Palette;

use super::*;
use crate::tui::weather::frame::CellSize;

/// The glyph of the current weather of the test forecasts: slight rain at day.
const RAIN: &str = "\u{e318}";

/// A cache on a Kitty terminal with cells of 8 x 16 pixels.
fn kitty() -> PictureCache {
    let cell = CellSize {
        width: 8,
        height: 16,
    };
    PictureCache::new(Start::for_kitty(cell), true)
}

/// One frame. The flush before it ends the frame before, so `placed` shows this frame only.
fn draw_with(terminal: &mut Terminal<TestBackend>, app: &mut App, pictures: &mut PictureCache) {
    pictures.flush(&mut Vec::new()).unwrap();
    terminal
        .draw(|frame| draw(frame, app, pictures, &clock(), &mut TabBar::default()))
        .unwrap();
}

/// Draws a screen with rendered icons. A new icon renders synchronously in its first frame.
fn screen_with_pictures(
    app: &mut App,
    pictures: &mut PictureCache,
    (width, height): (u16, u16),
) -> Terminal<TestBackend> {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    draw_with(&mut terminal, app, pictures);
    terminal
}

/// The rows of the first entry and the weather pane.
fn areas(app: &App) -> (Rect, Rect) {
    let (_, entry) = app.mouse.layout.entries[0];
    (entry, app.mouse.layout.weather)
}

/// The rain picture in a box of `size` pixels.
fn rain(size: (u32, u32), dimmed: bool) -> IconKey {
    IconKey {
        icon: Icon::CloudRain,
        look: Look::plain(Weight::Duotone, Color::Blue),
        size,
        dimmed,
        palette: Palette::default(),
    }
}

#[test]
fn the_entry_and_the_header_show_the_picture_of_the_current_weather() {
    let mut pictures = kitty();
    let mut app = app_in(FrameLayout::Maximal);
    let terminal = screen_with_pictures(&mut app, &mut pictures, (80, 26));
    let (entry, weather) = areas(&app);
    assert_eq!(
        cell(&terminal, entry.x + 1, entry.y).symbol(),
        " ",
        "no glyph below the picture"
    );
    let placed = pictures.placed();
    // The place pane has the focus, so the header shows the dimmed form.
    assert!(placed.contains(&(
        rain((64, 64), true),
        Rect::new(weather.x + 1, weather.y, 8, 4)
    )));
    assert!(placed.contains(&(rain((32, 32), false), Rect::new(entry.x, entry.y, 4, 2))));
    // Every entry has a forecast, so every entry and the header show a picture from frame one.
    assert_eq!(
        placed.len(),
        1 + app.mouse.layout.entries.len(),
        "{placed:?}"
    );
}

#[test]
fn the_header_has_4_rows_beside_the_picture() {
    let mut pictures = kitty();
    let mut app = app_in(FrameLayout::Maximal);
    let terminal = screen_with_pictures(&mut app, &mut pictures, (100, 30));
    let (_, weather) = areas(&app);
    let text = |row| row_of(&terminal, weather.y + row);
    assert!(
        text(0).contains("★ Leipzig, Saxony · Germany"),
        "{}",
        shown(&terminal)
    );
    assert!(
        text(1).contains("Slight rain · +11°C · feels like"),
        "{}",
        shown(&terminal)
    );
    assert!(
        text(2).contains("3.6 mm 82% · UV 2 · 6.2 h sun"),
        "{}",
        shown(&terminal)
    );
    assert!(text(3).contains("Dawn 06:55 · "), "{}", shown(&terminal));
    assert!(
        text(4).contains("├──"),
        "the rule under 4 rows: {}",
        shown(&terminal)
    );
    assert!(text(5).contains("Thu 19 Nov"), "{}", shown(&terminal));
}

#[test]
fn the_minimal_header_starts_with_the_title() {
    let mut pictures = kitty();
    let mut app = app_in(FrameLayout::Minimal);
    let terminal = screen_with_pictures(&mut app, &mut pictures, (100, 30));
    let (_, weather) = areas(&app);
    let text = |row| row_of(&terminal, weather.y + row);
    assert!(
        text(0).contains("★ Leipzig, Saxony · Germany"),
        "{}",
        shown(&terminal)
    );
    assert!(text(0).contains("51.34°N 12.37°E"), "{}", shown(&terminal));
    assert!(text(1).contains("Slight rain"), "{}", shown(&terminal));
    assert!(text(2).contains("3.6 mm 82%"), "{}", shown(&terminal));
    assert!(text(3).contains("Dawn 06:55"), "{}", shown(&terminal));
    assert!(text(4).contains("────"), "{}", shown(&terminal));
}

#[test]
fn the_weather_pane_with_the_focus_shows_the_bright_header() {
    let mut pictures = kitty();
    let mut app = app_in(FrameLayout::Maximal);
    app.pane = Pane::Weather;
    screen_with_pictures(&mut app, &mut pictures, (80, 26));
    let (entry, _) = areas(&app);
    let placed = pictures.placed();
    assert!(placed.iter().any(|(key, _)| *key == rain((64, 64), false)));
    assert!(placed.contains(&(rain((32, 32), true), Rect::new(entry.x, entry.y, 4, 2))));
}

#[test]
fn without_pictures_the_header_box_and_the_entry_show_a_glyph() {
    let terminals = [
        PictureCache::new(Start::without_kitty(), true),
        PictureCache::new(
            Start::for_kitty(CellSize {
                width: 8,
                height: 16,
            }),
            false,
        ),
    ];
    for mut pictures in terminals {
        let mut app = app_in(FrameLayout::Maximal);
        let terminal = screen_with_pictures(&mut app, &mut pictures, (80, 26));
        let (entry, weather) = areas(&app);
        assert_eq!(cell(&terminal, entry.x, entry.y).symbol(), RAIN);
        assert_eq!(cell(&terminal, entry.x, entry.y).fg, Color::Blue);
        assert!(row_of(&terminal, entry.y).contains(" Leipzig"));
        assert_eq!(
            cell(&terminal, entry.x + 3, entry.y).symbol(),
            "L",
            "one glyph slot"
        );
        // The frame puts the glyph in column 1, on row 2 of the 4-row header.
        assert_eq!(
            cell(&terminal, weather.x + 1, weather.y + 1).symbol(),
            RAIN,
            "{}",
            shown(&terminal)
        );
        assert_eq!(
            cell(&terminal, weather.x + 1, weather.y + 1).fg,
            frame::dim_color()
        );
        assert_eq!(
            cell(&terminal, weather.x + 4, weather.y).symbol(),
            "★",
            "the text starts in column 4"
        );
        assert!(row_of(&terminal, weather.y + 1).contains("Slight rain · +11°C"));
        assert!(row_of(&terminal, weather.y + 3).contains("Dawn 06:55"));
        assert!(
            row_of(&terminal, weather.y + 4).contains("├──"),
            "{}",
            shown(&terminal)
        );
        assert!(pictures.placed().is_empty());
    }
}

#[test]
fn a_small_weather_pane_keeps_the_plain_header() {
    // 12 rows leave 8 rows in the weather box: too few for the 4 rows and a band. 22
    // columns stack the panes, and the weather box is too narrow for the picture and the text.
    for (width, height) in [(80, 12), (22, 40)] {
        let mut pictures = kitty();
        let mut app = app_in(FrameLayout::Maximal);
        let terminal = screen_with_pictures(&mut app, &mut pictures, (width, height));
        let (_, weather) = areas(&app);
        assert!(weather.width < 24 || weather.height < 11, "{weather:?}");
        assert!(
            row_of(&terminal, weather.y + 2).contains("──"),
            "{width}x{height}: {}",
            shown(&terminal)
        );
        assert!(
            pictures
                .placed()
                .iter()
                .all(|(key, _)| key.size == (32, 32)),
            "no header picture"
        );
    }
}

#[test]
fn a_place_without_a_forecast_has_no_icon_and_the_plain_header() {
    let mut pictures = kitty();
    let mut app = App::new(
        vec![crate::tui::weather::app::tests::place(
            "Talheim", None, 48.771, 9.882,
        )],
        FrameLayout::Maximal,
    );
    let terminal = screen_with_pictures(&mut app, &mut pictures, (80, 26));
    let (entry, weather) = areas(&app);
    assert_eq!(cell(&terminal, entry.x, entry.y).symbol(), "T");
    assert_eq!(cell(&terminal, entry.x, entry.y + 1).symbol(), "4");
    assert!(row_of(&terminal, weather.y).contains("Talheim"));
    assert!(row_of(&terminal, weather.y + 1).contains("no forecast yet"));
    assert!(pictures.placed().is_empty());
}

#[test]
fn the_help_box_hides_the_pictures() {
    let _ground = frame::test_ground(None);
    let mut pictures = kitty();
    let mut app = app_in(FrameLayout::Maximal);
    let mut terminal = screen_with_pictures(&mut app, &mut pictures, (80, 26));
    assert!(!pictures.placed().is_empty());
    app.apply(Action::Help);
    draw_with(&mut terminal, &mut app, &mut pictures);
    assert!(pictures.placed().is_empty());
}

#[test]
fn with_the_ground_of_the_terminal_the_help_box_keeps_the_pictures_beside_it() {
    let _ground = frame::test_ground(Some([30, 30, 46]));
    let mut pictures = kitty();
    let mut app = app_in(FrameLayout::Maximal);
    let mut terminal = screen_with_pictures(&mut app, &mut pictures, (80, 26));
    let before = pictures.placed().len();
    assert!(before > 0);
    app.apply(Action::Help);
    draw_with(&mut terminal, &mut app, &mut pictures);
    assert_eq!(pictures.placed().len(), before);
}

#[test]
fn a_box_without_cells_gets_no_picture() {
    use crate::{
        meteo::codes::condition,
        tui::weather::{
            draw::icon::weather_icon,
            frame::{Pictures as _, Shade},
        },
    };
    let mut pictures = kitty();
    let mut icon = weather_icon(&mut pictures, Some((condition(61), true)));
    assert_eq!(icon.size(Shade::Bright, 0, 2), None);
    assert_eq!(icon.size(Shade::Bright, 4, 0), None);
    assert!(
        !icon.place(Shade::Bright, Rect::new(0, 0, 4, 2)),
        "nothing is ready"
    );
    assert_eq!(
        icon.cell_size(),
        CellSize {
            width: 8,
            height: 16
        }
    );
}
