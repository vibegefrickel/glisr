//! The note of a list: the content lines above the links in the details. The cursor steps over
//! them, and they scroll with the links. The rows view shows no note.

use super::*;
use crate::model::{Link, LinkId};

/// The details of the list `Bavarian Forest` with `note` and two links in a pane of 20 rows. The
/// cursor stands in the right pane on its first line.
fn ridge_with_note(note: &str) -> App {
    let mut app = app_on(Selection::List(ListId(1)));
    app.library.lists[0].description = note.to_owned();
    app.library.lists[0].links = (1..=2)
        .map(|id| Link {
            id: LinkId(id),
            label: format!("Map {id}"),
            url: format!("https://example.org/{id}"),
            position: u32::try_from(id).unwrap(),
        })
        .collect();
    app.list_view = ListView::Details;
    app.pane = Pane::Content;
    app.content_rows = 20;
    app.content_from_top();
    app
}

/// The number of note lines of the view.
fn note_lines(app: &App) -> usize {
    app.content_lines()
        .iter()
        .filter(|line| matches!(line, ContentLine::Note(_)))
        .count()
}

#[test]
fn the_note_comes_first_then_an_empty_line_then_the_links() {
    let app = ridge_with_note("Day 1\n\nDay 3");
    assert_eq!(
        app.content_lines()[..5],
        [
            ContentLine::Note(0),
            ContentLine::Note(1),
            ContentLine::Note(2),
            ContentLine::Blank,
            ContentLine::Links,
        ]
    );
    assert_eq!(app.content_line(), Some(ContentLine::Links));
    assert_eq!(app.content_scroll, 0);
}

#[test]
fn the_note_wraps_at_the_width_of_the_last_draw() {
    let mut app = ridge_with_note("Three days on the ridge.");
    assert_eq!(note_lines(&app), 1);
    app.content_width = 10;
    assert_eq!(note_lines(&app), 3, "Three days / on the / ridge.");
}

#[test]
fn a_list_without_a_note_has_no_note_lines() {
    let app = ridge_with_note("");
    assert_eq!(note_lines(&app), 0);
    assert_eq!(app.content_lines()[0], ContentLine::Links);
    assert_eq!(app.content_cursor, 0);
}

#[test]
fn the_cursor_never_stands_on_a_note_line() {
    let mut app = ridge_with_note("Day 1\nDay 2");
    let heading = 3;
    for target in 0..heading {
        app.select_line(target);
        assert_eq!(app.content_cursor, heading, "a click on line {target}");
    }
    app.apply(Action::Up);
    assert_eq!(app.content_cursor, heading, "k stops at the first heading");
    app.apply(Action::Down);
    app.apply(Action::Up);
    assert_eq!(app.content_cursor, heading);
    app.apply(Action::Last);
    app.apply(Action::First);
    assert_eq!(app.content_cursor, heading, "gg goes to the first heading");
    app.content_cursor = 0;
    app.content_drawn(20, app.content_lines().len());
    assert_eq!(
        app.content_cursor, heading,
        "the draw moves the cursor off the note"
    );
}

#[test]
fn the_first_heading_shows_the_note_from_the_top() {
    let mut app = ridge_with_note("Day 1\nDay 2\nDay 3");
    app.content_drawn(6, app.content_lines().len());
    app.apply(Action::Last);
    assert!(app.content_scroll > 0, "the note scrolls away");
    app.apply(Action::First);
    assert_eq!(app.content_scroll, 0, "gg shows the note from the top");
    app.apply(Action::Last);
    for _ in 0..20 {
        app.apply(Action::Up);
    }
    assert_eq!(
        app.content_scroll, 0,
        "k up to the first heading shows the note"
    );
}

#[test]
fn a_note_taller_than_the_pane_shows_its_top_and_j_and_k_scroll_it() {
    let mut app = ridge_with_note("Day 1\nDay 2\nDay 3\nDay 4\nDay 5");
    app.content_drawn(3, app.content_lines().len());
    assert_eq!(
        (app.content_cursor, app.content_scroll),
        (6, 0),
        "the view starts at the top of the note, the heading is below the pane"
    );
    for scroll in 1..=4 {
        app.apply(Action::Down);
        assert_eq!((app.content_cursor, app.content_scroll), (6, scroll));
    }
    app.content_drawn(3, app.content_lines().len());
    assert_eq!(
        app.content_scroll, 4,
        "the draw keeps the scroll of the note"
    );
    app.apply(Action::Down);
    assert_eq!(
        (app.content_cursor, app.content_scroll),
        (7, 5),
        "with the heading in view, j moves the cursor"
    );
    app.apply(Action::Up);
    assert_eq!(
        (app.content_cursor, app.content_scroll),
        (6, 4),
        "k comes back to the heading as near to the top as the heading permits"
    );
    for scroll in (0..4).rev() {
        app.apply(Action::Up);
        assert_eq!((app.content_cursor, app.content_scroll), (6, scroll));
    }
    app.apply(Action::Up);
    assert_eq!((app.content_cursor, app.content_scroll), (6, 0));
    app.apply(Action::Last);
    app.apply(Action::First);
    assert_eq!(
        (app.content_cursor, app.content_scroll),
        (6, 0),
        "gg shows the top of the note"
    );
}

#[test]
fn the_rows_view_shows_no_note() {
    let mut app = ridge_with_note("Day 1\nDay 2");
    app.list_view = ListView::Rows;
    app.content_from_top();
    assert_eq!(note_lines(&app), 0);
    assert_eq!(
        app.content_line(),
        Some(ContentLine::Category(CategoryId(11)))
    );
    assert_eq!(app.content_cursor, 0);
}
