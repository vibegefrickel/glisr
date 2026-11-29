//! The lists view: the header, the column titles and one row per list.

use ratatui::style::Color;

use super::*;

/// The screen row of the first list, the starred list `Bavarian Forest`.
fn first_row(app: &App) -> u16 {
    app.mouse.layout.lines[0].1.y
}

#[test]
fn the_table_shows_the_titles_and_one_row_per_list() {
    let mut app = content_app(Selection::Lists);
    let terminal = drawn(&mut app, 140, 26);
    let (x, y) = find(&terminal, "name");
    let titles = row_of(&terminal, y);
    for title in ["rows", "total", "base", "worn", "consumable", "description"] {
        assert!(titles.contains(title), "{title} in {titles}");
    }
    let content = app.mouse.layout.content;
    for x in [x, content.x + 1, content.right() - 2] {
        let title = cell(&terminal, x, y);
        assert_eq!(
            (title.fg, title.bg),
            (Color::White, Color::DarkGray),
            "the titles are a neutral block across the pane"
        );
    }
    let line = row_of(&terminal, first_row(&app));
    assert!(line.contains("│ ★ Bavarian Forest "), "{line}");
    for part in [
        "8  2686 g  466 g  220 g      2000 g",
        "Three days on the ridge.",
    ] {
        assert!(line.contains(part), "{part} in {line}");
    }
    let (x, y) = find(&terminal, "Winter overnighter");
    assert_eq!(cell(&terminal, x - 2, y).symbol(), " ", "no star");
    assert!(row_of(&terminal, y).contains("Snow camp"));
    assert!(screen(&terminal).contains("★ Elbe by bike"));
}

#[test]
fn a_narrow_pane_drops_the_description_then_the_last_numbers() {
    let mut app = content_app(Selection::Lists);
    let terminal = drawn(&mut app, 80, 26);
    let line = row_of(&terminal, first_row(&app));
    assert!(line.contains("★ Bavarian") && line.contains('…'), "{line}");
    assert!(line.contains("8  2686 g  466 g  220 g"), "{line}");
    assert!(!line.contains("2000 g"), "{line}");
    assert!(!line.contains("Three days"), "{line}");
    let (_, y) = find(&terminal, "name");
    assert!(
        !row_of(&terminal, y).contains("consumable"),
        "{}",
        shown(&terminal)
    );
}

#[test]
fn a_very_narrow_pane_cuts_the_names() {
    let mut app = content_app(Selection::Lists);
    app.panes = frame::Panes::new(FrameLayout::Minimal, true);
    let terminal = drawn(&mut app, 60, 26);
    let text = screen(&terminal);
    assert!(text.contains("★ Bavaria"), "{}", shown(&terminal));
    assert!(text.contains('…'), "{}", shown(&terminal));
}

#[test]
fn the_rows_start_below_the_titles() {
    let mut app = content_app(Selection::Lists);
    let terminal = drawn(&mut app, 80, 26);
    let (_, titles) = find(&terminal, "name");
    let rows: Vec<u16> = app
        .mouse
        .layout
        .lines
        .iter()
        .map(|(_, rect)| rect.y)
        .collect();
    assert_eq!(rows, [titles + 1, titles + 2, titles + 3]);
}

#[test]
fn the_header_shows_the_lists_icon_and_the_list_count() {
    let mut app = content_app(Selection::Lists);
    let terminal = drawn(&mut app, 80, 26);
    let top = app.mouse.layout.content.y;
    assert_eq!(
        content_row(&terminal, &app, top).trim(),
        "Lists",
        "{}",
        shown(&terminal)
    );
    assert_eq!(
        content_row(&terminal, &app, top + 1).trim(),
        "\u{f0756}  3 lists"
    );
    let (_, titles) = find(&terminal, "name");
    assert_eq!(titles, top + 5, "the table starts below the rule");
    let mut app = content_app(Selection::Lists);
    app.library.lists.truncate(1);
    let terminal = drawn(&mut app, 80, 12);
    assert!(
        content_row(&terminal, &app, top).contains("Lists · 1 list"),
        "{}",
        shown(&terminal)
    );
}

#[test]
fn a_rule_parts_the_templates_from_the_trip_lists() {
    let mut app = content_app(Selection::Lists);
    app.library.lists[1].template = true;
    let terminal = drawn(&mut app, 140, 26);
    let first = first_row(&app);
    let content = |y: u16| content_row(&terminal, &app, y);
    assert!(
        content(first).contains("Winter overnighter"),
        "{}",
        shown(&terminal)
    );
    assert!(
        content(first + 1).trim().starts_with("────"),
        "{}",
        shown(&terminal)
    );
    assert!(
        content(first + 2).contains("Bavarian Forest"),
        "{}",
        shown(&terminal)
    );
}
