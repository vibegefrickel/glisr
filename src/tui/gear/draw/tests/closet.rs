//! The closet view: the header, the headings with the count and the subtotal, the item rows, the cursor, the
//! filter and the narrow pane.

use ratatui::style::{Color, Modifier};

use super::*;
use crate::{
    model::{ClosetCategoryId, Grams, Item, ItemId},
    tui::gear::app::tests::type_filter,
};

#[test]
fn a_heading_shows_the_item_count_and_the_subtotal() {
    let mut app = content_app(Selection::Closet);
    let terminal = drawn(&mut app, 80, 26);
    let (_, y) = find(&terminal, "Shelter");
    assert!(
        row_of(&terminal, y).contains("3 items  988 g"),
        "{}",
        shown(&terminal)
    );
    let (x, y) = find(&terminal, "Kitchen");
    assert!(
        row_of(&terminal, y).contains("3 items  1132 g"),
        "{}",
        shown(&terminal)
    );
    let content = app.mouse.layout.content;
    for x in [x, content.x + 1, content.right() - 2] {
        let heading = cell(&terminal, x, y);
        assert_eq!((heading.fg, heading.bg), (Color::White, Color::DarkGray));
        assert!(heading.modifier.contains(Modifier::BOLD));
    }
    assert!(
        content_row(&terminal, &app, y - 1).trim().is_empty(),
        "an empty line before the heading{}",
        shown(&terminal)
    );
}

#[test]
fn an_item_row_shows_the_name_the_description_the_weight_and_the_uses() {
    let mut library = crate::tui::gear::app::tests::library();
    library.items.push(Item {
        id: ItemId(9),
        name: "Umbrella".to_owned(),
        description: String::new(),
        weight: Grams::new(180),
        closet_category: ClosetCategoryId(3),
    });
    let mut app = App::new(library, FrameLayout::Maximal);
    app.pane = Pane::Content;
    let terminal = drawn(&mut app, 120, 26);
    let (_, y) = find(&terminal, "Tarp");
    let line = row_of(&terminal, y);
    for part in ["  Tarp ", "DCF 2.5 x 3 m, guylines", "312 g  2 lists"] {
        assert!(line.contains(part), "{part} in {line}");
    }
    let (_, y) = find(&terminal, "Stakes");
    assert!(
        row_of(&terminal, y).contains("66 g   1 list"),
        "{}",
        shown(&terminal)
    );
    let (_, y) = find(&terminal, "Umbrella");
    assert!(
        row_of(&terminal, y).contains("180 g   unused"),
        "{}",
        shown(&terminal)
    );
}

#[test]
fn the_cursor_line_takes_the_selection_of_the_pane() {
    let mut app = content_app(Selection::Closet);
    app.apply(Action::Down);
    let terminal = drawn(&mut app, 80, 26);
    let (x, y) = find(&terminal, "Tarp");
    assert_eq!(cell(&terminal, x, y).bg, frame::selection().bg.unwrap());
    app.pane = Pane::Lists;
    let terminal = drawn(&mut app, 80, 26);
    assert_eq!(
        cell(&terminal, x, y).bg,
        frame::unfocused_selection().bg.unwrap()
    );
}

#[test]
fn a_narrow_pane_cuts_the_description_first() {
    let mut app = content_app(Selection::Closet);
    app.panes = frame::Panes::new(FrameLayout::Minimal, true);
    let terminal = drawn(&mut app, 60, 26);
    let (_, y) = find(&terminal, "Tarp");
    let line = row_of(&terminal, y);
    assert!(line.contains("312 g  2 lists"), "{line}");
    assert!(!line.contains("guylines"), "{line}");
}

#[test]
fn the_filter_shows_the_matching_items_only() {
    let mut app = content_app(Selection::Closet);
    type_filter(&mut app, "merino");
    let terminal = drawn(&mut app, 80, 26);
    let text = screen(&terminal);
    assert!(text.contains("Wool socks"), "{}", shown(&terminal));
    assert!(text.contains("Clothing"), "{}", shown(&terminal));
    assert!(!text.contains("Tarp"), "{}", shown(&terminal));
    assert!(row_of(&terminal, 25).contains("filter: merino · Esc clears"));
}

#[test]
fn a_short_pane_scrolls_to_the_cursor() {
    let mut app = content_app(Selection::Closet);
    app.apply(Action::Last);
    let terminal = drawn(&mut app, 80, 9);
    let text = screen(&terminal);
    assert!(text.contains("Wool socks"), "{}", shown(&terminal));
    assert!(!text.contains("Shelter"), "{}", shown(&terminal));
    let lines: Vec<usize> = app
        .mouse
        .layout
        .lines
        .iter()
        .map(|(index, _)| *index)
        .collect();
    // The short header and its rule leave two rows for the items.
    assert_eq!(lines, [11, 12]);
}

#[test]
fn the_header_shows_the_closet_icon_the_counts_and_the_weight() {
    let mut app = content_app(Selection::Closet);
    let terminal = drawn(&mut app, 80, 26);
    let content = app.mouse.layout.content;
    let top = content.y;
    let title = content_row(&terminal, &app, top);
    assert_eq!(title.trim(), "Closet", "{}", shown(&terminal));
    // The text starts in column 4, after the gap and the glyph box of 2 columns.
    let name = cell(&terminal, content.x + 4, top);
    assert_eq!(name.symbol(), "C", "{}", shown(&terminal));
    assert!(name.modifier.contains(Modifier::BOLD), "{name:?}");
    assert_eq!(
        content_row(&terminal, &app, top + 1).trim(),
        "\u{f02c8}  8 items · 3 categories · 2400 g"
    );
    assert!(
        row_of(&terminal, top + 4).contains("├────"),
        "{}",
        shown(&terminal)
    );
}

#[test]
fn a_small_pane_gets_the_short_closet_header() {
    let mut app = content_app(Selection::Closet);
    let terminal = drawn(&mut app, 80, 12);
    let top = app.mouse.layout.content.y;
    assert_eq!(
        content_row(&terminal, &app, top).trim(),
        "Closet · 8 items · 3 categories · 2400 g",
        "{}",
        shown(&terminal)
    );
    assert!(row_of(&terminal, top + 1).contains("├────"));
}

#[test]
fn the_heading_in_the_pane_without_the_focus_is_readable_and_calmer() {
    let mut app = app_on(Selection::Closet);
    app.pane = Pane::Lists;
    let terminal = drawn(&mut app, 80, 26);
    let (_, y) = find(&terminal, "3 items  1132 g");
    let heading = cell(&terminal, app.mouse.layout.content.x + 1, y);
    assert_eq!((heading.fg, heading.bg), (Color::Gray, Color::DarkGray));
    assert!(
        !heading.modifier.contains(Modifier::DIM),
        "{}",
        shown(&terminal)
    );
}
