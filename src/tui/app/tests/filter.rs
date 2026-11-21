//! The `/` filter of both panes.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::*;

fn press(app: &mut App, code: KeyCode) {
    app.filter_key(KeyEvent::new(code, KeyModifiers::NONE));
}

#[test]
fn the_left_filter_matches_the_list_names_and_keeps_the_fixed_entries() {
    let mut app = app();
    app.apply(Action::Down);
    app.apply(Action::Filter);
    assert_eq!(app.mode(), Mode::Filter);
    for character in "ELBE".chars() {
        press(&mut app, KeyCode::Char(character));
    }
    assert_eq!(
        app.entries,
        [
            Selection::Closet,
            Selection::Lists,
            Selection::List(ListId(2))
        ]
    );
    assert_eq!(app.starred, 1);
    assert_eq!(
        app.selection(),
        Selection::List(ListId(2)),
        "a new filter puts the cursor on the first list that matches"
    );
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.mode(), Mode::Normal);
    assert_eq!(app.status.text, "filter: ELBE · Esc clears");
}

#[test]
fn a_filter_without_a_matching_list_puts_the_cursor_on_the_closet() {
    let mut app = app();
    app.apply(Action::Last);
    type_filter(&mut app, "zz");
    assert_eq!(app.entries.len(), FIXED_ENTRIES);
    assert_eq!(app.selection(), Selection::Closet);
    app.apply(Action::Back);
    assert_eq!(
        app.selection(),
        Selection::Closet,
        "a cleared filter starts at the top"
    );
}

#[test]
fn esc_clears_the_filter_while_typing_and_after() {
    let mut app = app();
    app.apply(Action::Filter);
    press(&mut app, KeyCode::Char('x'));
    assert_eq!(app.entries.len(), 2);
    press(&mut app, KeyCode::Esc);
    assert!(app.entry_filter.is_empty());
    assert_eq!(app.entries.len(), 5);
    type_filter(&mut app, "winter");
    assert_eq!(app.entries.len(), 3);
    assert_eq!(
        app.apply(Action::Back),
        None,
        "the first Esc clears the filter"
    );
    assert_eq!(app.entries.len(), 5);
    assert_eq!(app.apply(Action::Back), Some(Command::Quit));
}

#[test]
fn backspace_edits_the_filter() {
    let mut app = app();
    app.apply(Action::Filter);
    for character in "elbz".chars() {
        press(&mut app, KeyCode::Char(character));
    }
    assert_eq!(app.entries.len(), 2);
    press(&mut app, KeyCode::Backspace);
    assert_eq!(app.entry_filter.text(), "elb");
    assert_eq!(app.entries.len(), 3);
    press(&mut app, KeyCode::F(5));
    assert_eq!(
        app.entry_filter.text(),
        "elb",
        "a key without an edit does nothing"
    );
}

#[test]
fn the_right_filter_matches_the_item_names_and_descriptions_in_the_closet() {
    let mut app = app();
    app.pane = Pane::Content;
    type_filter(&mut app, "ti");
    assert_eq!(
        app.content_lines(),
        [
            ContentLine::ClosetCategory(ClosetCategoryId(1)),
            ContentLine::Item(ItemId(2)),
            ContentLine::Blank,
            ContentLine::ClosetCategory(ClosetCategoryId(2)),
            ContentLine::Item(ItemId(4)),
        ],
        "the shepherd hooks and the burner are Ti, the other headings go away"
    );
    assert!(
        app.entry_filter.is_empty(),
        "each pane keeps its own filter"
    );
    assert_eq!(app.filter().text(), "ti");
}

#[test]
fn the_right_filter_narrows_a_list_to_the_matching_rows() {
    let mut app = app_on(Selection::List(ListId(1)));
    app.pane = Pane::Content;
    app.apply(Action::Down);
    type_filter(&mut app, "merino");
    assert_eq!(app.content_cursor, 0);
    assert_eq!(
        app.content_lines(),
        [
            ContentLine::Category(CategoryId(13)),
            ContentLine::Row(CategoryId(13), RowId(1308)),
        ]
    );
    assert_eq!(app.apply(Action::Back), None);
    assert!(app.content_filter.is_empty());
    assert_eq!(app.pane, Pane::Content, "the first Esc clears the filter");
}

#[test]
fn the_right_filter_matches_the_names_and_descriptions_of_the_lists_table() {
    let mut app = app_on(Selection::Lists);
    app.pane = Pane::Content;
    type_filter(&mut app, "snow");
    assert_eq!(app.content_lines(), [ContentLine::List(ListId(3))]);
}

#[test]
fn a_new_entry_drops_the_filter_of_the_right_pane() {
    let mut app = app();
    app.pane = Pane::Content;
    type_filter(&mut app, "tarp");
    app.pane = Pane::Lists;
    app.apply(Action::Down);
    assert!(app.content_filter.is_empty());
    app.pane = Pane::Content;
    type_filter(&mut app, "x");
    app.pane = Pane::Lists;
    type_filter(&mut app, "e");
    assert!(
        app.content_filter.is_empty(),
        "a new left filter drops it too"
    );
}
