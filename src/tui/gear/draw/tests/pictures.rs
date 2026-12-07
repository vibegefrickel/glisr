//! The Phosphor pictures on a Kitty terminal: their cells and pixel sizes, the tint of each kind,
//! the glyph fallback and the config switch.

use ratatui::style::Color;
use tuilibr::icons::{Icon, IconKey, Look};
use tuilibr::terminal::Palette;

use super::*;
use crate::{
    model::ListKind,
    tui::gear::{
        colors::{FIXED_ENTRY, kind_color},
        format::{CLOSET, LISTS, kind_icon},
        frame::CellSize,
    },
};

/// A cell of 8 x 16 pixels: an entry picture is 4 x 2 cells and a header picture is 8 x 4 cells.
const CELL: CellSize = CellSize {
    width: 8,
    height: 16,
};

/// Selects the first list and gives it `kind`.
fn app_with_kind(kind: ListKind) -> App {
    let mut app = app_on(Selection::List(ListId(1)));
    app.library.lists[0].kind = kind;
    app
}

/// The area of the entry that shows the first list.
fn list_entry_area(app: &App) -> Rect {
    let index = app
        .entries
        .iter()
        .position(|entry| *entry == Selection::List(ListId(1)))
        .unwrap();
    app.mouse
        .layout
        .entries
        .iter()
        .find(|(entry, _)| *entry == index)
        .map(|(_, area)| *area)
        .unwrap()
}

/// The expected rendered copy of a list kind.
fn key(kind: ListKind, size: (u32, u32), dimmed: bool) -> IconKey {
    IconKey {
        icon: kind_icon(kind),
        look: Look::badge(kind_color(kind)),
        size,
        dimmed,
        palette: Palette::default(),
    }
}

#[test]
fn kitty_places_the_kind_picture_in_an_entry_and_in_the_header() {
    let mut app = app_with_kind(ListKind::Gear);
    let (terminal, pictures) = drawn_with_start(&mut app, 120, 30, Start::for_kitty(CELL), true);
    let entry = list_entry_area(&app);
    let content = app.mouse.layout.content;
    let placed = pictures.placed();
    let entry_picture = Rect { width: 4, ..entry };
    assert!(
        placed.contains(&(key(ListKind::Gear, (32, 32), false), entry_picture)),
        "{placed:?}"
    );
    let header = Rect::new(content.x + 1, content.y, 8, 4);
    assert!(
        placed.contains(&(key(ListKind::Gear, (64, 64), true), header)),
        "the content pane has no focus: {placed:?}"
    );
    assert_eq!(cell(&terminal, entry.x, entry.y).symbol(), " ", "no glyph");
    assert_eq!(cell(&terminal, entry.x + 5, entry.y).symbol(), "★");
    assert_eq!(
        find(&terminal, "Bavarian Forest ★"),
        (content.x + 10, content.y),
        "the header text follows the picture box"
    );
}

#[test]
fn the_content_with_the_focus_gets_the_bright_header_picture() {
    let mut app = app_with_kind(ListKind::Gear);
    app.pane = Pane::Content;
    let (_, pictures) = drawn_with_start(&mut app, 120, 30, Start::for_kitty(CELL), true);
    let entry = list_entry_area(&app);
    let content = app.mouse.layout.content;
    let placed = pictures.placed();
    assert!(placed.contains(&(
        key(ListKind::Gear, (64, 64), false),
        Rect::new(content.x + 1, content.y, 8, 4),
    )));
    assert!(
        placed.contains(&(
            key(ListKind::Gear, (32, 32), true),
            Rect { width: 4, ..entry },
        )),
        "the left pane has no focus: {placed:?}"
    );
}

#[test]
fn every_kind_takes_its_icon_and_tint_in_the_entry_and_the_header() {
    for kind in ListKind::ALL {
        let mut app = app_with_kind(kind);
        let (_, pictures) = drawn_with_start(&mut app, 100, 30, Start::for_kitty(CELL), true);
        let entry = list_entry_area(&app);
        let content = app.mouse.layout.content;
        let placed = pictures.placed();
        assert!(
            placed.contains(&(key(kind, (32, 32), false), Rect { width: 4, ..entry },)),
            "{kind:?} entry: {placed:?}"
        );
        assert!(
            placed.contains(&(
                key(kind, (64, 64), true),
                Rect::new(content.x + 1, content.y, 8, 4),
            )),
            "{kind:?} header: {placed:?}"
        );
    }
}

#[test]
fn without_kitty_or_with_the_config_off_the_glyphs_show() {
    for (start, enabled) in [
        (Start::without_kitty(), true),
        (Start::for_kitty(CELL), false),
    ] {
        let mut app = app_with_kind(ListKind::Gear);
        let (terminal, pictures) = drawn_with_start(&mut app, 100, 30, start, enabled);
        let entry = list_entry_area(&app);
        let content = app.mouse.layout.content;
        let glyph = Icon::Backpack.glyph();
        assert_eq!(
            cell(&terminal, entry.x, entry.y).symbol(),
            glyph.to_string()
        );
        assert_eq!(cell(&terminal, entry.x, entry.y).fg, Color::Blue);
        assert_eq!(cell(&terminal, entry.x + 3, entry.y).symbol(), "★");
        let header_glyph = cell(&terminal, content.x + 1, content.y + 1);
        assert_eq!(header_glyph.symbol(), glyph.to_string());
        assert_eq!(header_glyph.fg, frame::dim_color());
        assert_eq!(
            find(&terminal, "Bavarian Forest ★"),
            (content.x + 4, content.y),
            "the header glyph takes 2 columns"
        );
        assert!(pictures.placed().is_empty());
    }
}

#[test]
fn the_fixed_entries_and_their_headers_take_their_icons_on_grey() {
    for (selection, icon) in [(Selection::Closet, CLOSET), (Selection::Lists, LISTS)] {
        let mut app = app_on(selection);
        let (terminal, pictures) =
            drawn_with_start(&mut app, 100, 30, Start::for_kitty(CELL), true);
        let fixed = match selection {
            Selection::Closet => 0,
            _ => 1,
        };
        let entry = app.mouse.layout.entries[fixed].1;
        let content = app.mouse.layout.content;
        let key = |size, dimmed| IconKey {
            icon,
            look: Look::badge(FIXED_ENTRY),
            size,
            dimmed,
            palette: Palette::default(),
        };
        let placed = pictures.placed();
        assert!(
            placed.contains(&(key((32, 32), false), Rect { width: 4, ..entry })),
            "{selection:?} entry: {placed:?}"
        );
        assert!(
            placed.contains(&(
                key((64, 64), true),
                Rect::new(content.x + 1, content.y, 8, 4)
            )),
            "{selection:?} header: {placed:?}"
        );
        assert_eq!(cell(&terminal, entry.x, entry.y).symbol(), " ", "no glyph");
    }
}

#[test]
fn an_overlay_hides_the_pictures() {
    let _ground = frame::test_ground(None);
    let mut app = app();
    let (mut terminal, mut pictures) =
        drawn_with_start(&mut app, 100, 30, Start::for_kitty(CELL), true);
    assert!(!pictures.placed().is_empty());
    app.apply(Action::Help);
    redraw(&mut terminal, &mut app, &mut pictures);
    assert!(pictures.placed().is_empty());
}

#[test]
fn with_the_ground_of_the_terminal_an_overlay_keeps_the_icons_and_drops_the_selection_ground() {
    let _ground = frame::test_ground(Some([30, 30, 46]));
    let mut app = app();
    let (mut terminal, mut pictures) =
        drawn_with_start(&mut app, 100, 30, Start::for_kitty(CELL), true);
    let (_, icon) = pictures.placed()[0];
    let text = icon.right() + 2;
    assert_eq!(cell(&terminal, text, icon.y).bg, Color::White, "selected");
    app.apply(Action::Help);
    redraw(&mut terminal, &mut app, &mut pictures);
    assert!(pictures.placed().iter().any(|(_, cells)| *cells == icon));
    assert_ne!(cell(&terminal, text, icon.y).bg, Color::White, "no ground");
}
