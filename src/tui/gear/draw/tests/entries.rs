//! The left pane: the two rows of an entry, the fixed entries and the starred lists with a rule
//! under each group, the compact list of a short pane and the scroll.

use ratatui::style::Color;

use super::*;
use crate::{
    model::{ListId, ListKind},
    tui::gear::{
        app::{
            EntryList,
            tests::{app_without_stars, library, list},
        },
        colors::FIXED_ENTRY,
    },
};

/// The cells of the picture box with the icon and of the blank column after it.
const ICON_COLUMNS: u16 = 3;

/// The text of the two rows of entry `index`, without the icon.
fn entry_rows(terminal: &Terminal<TestBackend>, app: &App, index: usize) -> (String, String) {
    let (_, rect) = app
        .mouse
        .layout
        .entries
        .iter()
        .find(|(entry, _)| *entry == index)
        .unwrap();
    let text = |y| {
        (rect.x + ICON_COLUMNS..rect.right())
            .map(|x| cell(terminal, x, y).symbol().to_owned())
            .collect::<String>()
    };
    (text(rect.y), text(rect.y + 1))
}

#[test]
fn an_entry_shows_the_pill_and_the_weights() {
    let mut app = app();
    let terminal = drawn(&mut app, 80, 26);
    let (first, second) = entry_rows(&terminal, &app, 0);
    assert!(first.starts_with("Closet "), "{first}");
    assert!(first.trim_end().ends_with(" 8"), "{first}");
    assert_eq!(second.trim_end(), "3 categories · 2400 g");
    let (first, second) = entry_rows(&terminal, &app, 1);
    assert!(
        first.starts_with("Lists ") && first.trim_end().ends_with(" 3"),
        "{first}"
    );
    assert_eq!(second.trim_end(), "2 starred");
    let (first, second) = entry_rows(&terminal, &app, 2);
    assert!(first.starts_with("★ Bavarian Forest "), "{first}");
    assert!(first.trim_end().ends_with(" 8"), "{first}");
    assert_eq!(second.trim_end(), "base 466 g · total 2686 g");
    let (first, _) = entry_rows(&terminal, &app, 4);
    assert!(first.starts_with("Winter overnighter "), "{first}");
}

#[test]
fn the_fixed_entries_and_the_starred_lists_have_a_rule_under_them() {
    let mut app = app();
    let terminal = drawn(&mut app, 80, 26);
    assert_eq!(app.entry_list, EntryList::Split);
    let rows: Vec<u16> = app
        .mouse
        .layout
        .entries
        .iter()
        .map(|(_, rect)| rect.y)
        .collect();
    assert_eq!(rows, [1, 3, 6, 8, 11]);
    for y in [5, 10] {
        let line = row_of(&terminal, y);
        assert!(line.starts_with("├────"), "{line}");
        assert!(line.contains("─┤"), "{line}");
    }
    let mut minimal = app_on(Selection::Closet);
    minimal.panes = frame::Panes::new(FrameLayout::Minimal, true);
    let terminal = drawn(&mut minimal, 80, 26);
    assert!(
        row_of(&terminal, 4).starts_with("──────"),
        "{}",
        shown(&terminal)
    );
    assert!(
        row_of(&terminal, 9).starts_with("──────"),
        "{}",
        shown(&terminal)
    );
}

#[test]
fn without_a_starred_list_one_rule_follows_the_fixed_entries() {
    let mut app = app_without_stars();
    let terminal = drawn(&mut app, 80, 26);
    let rows: Vec<u16> = app
        .mouse
        .layout
        .entries
        .iter()
        .map(|(_, rect)| rect.y)
        .collect();
    assert_eq!(rows, [1, 3, 6, 8, 10]);
    assert!(row_of(&terminal, 5).starts_with("├────"));
    let (first, _) = entry_rows(&terminal, &app, 2);
    assert!(first.starts_with("Bavarian Forest "), "{first}");
    assert!(!screen(&terminal).contains('★'), "{}", shown(&terminal));
}

#[test]
fn a_short_pane_scrolls_the_whole_list() {
    let mut app = app();
    let terminal = drawn(&mut app, 80, 9);
    assert_eq!(app.entry_list, EntryList::Compact);
    assert_eq!(app.entry_rows, 2);
    assert!(
        (0..9).all(|y| !row_of(&terminal, y).starts_with('├')),
        "the left pane has no rule{}",
        shown(&terminal)
    );
    app.apply(Action::Last);
    let terminal = drawn(&mut app, 80, 9);
    let text = screen(&terminal);
    assert!(text.contains("Winter overnighter"), "{}", shown(&terminal));
    assert!(!text.contains("Closet  "), "{}", shown(&terminal));
    let indices: Vec<usize> = app
        .mouse
        .layout
        .entries
        .iter()
        .map(|(index, _)| *index)
        .collect();
    assert_eq!(indices, [3, 4]);
    // A taller pane goes back to the split list and starts its scroll again.
    drawn(&mut app, 80, 26);
    assert_eq!((app.entry_list, app.entry_scroll), (EntryList::Split, 0));
}

#[test]
fn only_the_lists_under_the_last_rule_scroll() {
    let mut library = library();
    for id in 10..22 {
        library
            .lists
            .push(list(id, &format!("Day hike {id}"), false, Vec::new()));
    }
    let mut app = App::new(library, FrameLayout::Maximal);
    app.apply(Action::Last);
    let terminal = drawn(&mut app, 80, 26);
    let text = screen(&terminal);
    assert!(text.contains("Day hike 21"), "{}", shown(&terminal));
    assert!(!text.contains("Winter overnighter"), "{}", shown(&terminal));
    for pinned in ["Closet", "Lists", "★ Bavarian Forest", "★ Elbe by bike"] {
        assert!(text.contains(pinned), "{pinned}{}", shown(&terminal));
    }
}

#[test]
fn the_selected_entry_takes_the_selection() {
    let mut app = app_on(Selection::List(ListId(2)));
    let terminal = drawn(&mut app, 80, 26);
    let (x, y) = find(&terminal, "★ Elbe");
    assert_eq!(cell(&terminal, x, y).bg, frame::selection().bg.unwrap());
    let (x, y) = find(&terminal, "Closet");
    assert_ne!(cell(&terminal, x, y).bg, frame::selection().bg.unwrap());
}

#[test]
fn each_entry_shows_its_icon_in_the_colour_of_its_kind() {
    let mut app = app();
    app.library.lists[1].kind = ListKind::Winter;
    let terminal = drawn(&mut app, 80, 26);
    let icon = |index: usize| {
        let (_, rect) = app
            .mouse
            .layout
            .entries
            .iter()
            .find(|(entry, _)| *entry == index)
            .unwrap();
        (
            cell(&terminal, rect.x, rect.y),
            cell(&terminal, rect.x + 1, rect.y),
        )
    };
    let (closet, after) = icon(0);
    assert_eq!(closet.symbol(), "\u{f02c8}", "{}", shown(&terminal));
    assert_eq!(closet.fg, FIXED_ENTRY);
    assert_eq!(after.symbol(), " ");
    assert_eq!(icon(1).0.symbol(), "\u{f0756}");
    let (gear, _) = icon(2);
    assert_eq!((gear.symbol(), gear.fg), ("\u{f0e10}", Color::Blue));
    let winter = app
        .entries
        .iter()
        .position(|entry| *entry == Selection::List(ListId(3)))
        .unwrap();
    let (snowflake, _) = icon(winter);
    assert_eq!(
        (snowflake.symbol(), snowflake.fg),
        ("\u{f0717}", Color::Cyan)
    );
}
