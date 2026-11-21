//! The wheel and the click on a fixed screen layout: the entries at the left, the lines of the
//! content at the right.

use ratatui::layout::Rect;
use tuilibr::cells;

use super::*;
use crate::tui::gear::app::{
    ContentLine, Mode, Selection,
    tests::{app, type_filter},
};

fn laid_out() -> App {
    let mut app = app();
    app.content_rows = 20;
    app.mouse.layout = ScreenLayout {
        screen: Rect::new(0, 0, 80, 26),
        lists: Rect::new(1, 1, 30, 22),
        content: Rect::new(33, 1, 46, 22),
        entries: (0..5)
            .map(|index| (index, Rect::new(1, 1 + cells::to_u16(index) * 2, 30, 2)))
            .collect(),
        lines: (0..13)
            .map(|index| (index, Rect::new(33, 1 + cells::to_u16(index), 46, 1)))
            .collect(),
    };
    app
}

fn event(kind: MouseEventKind, column: u16, row: u16) -> MouseEvent {
    MouseEvent {
        kind,
        column,
        row,
        modifiers: KeyModifiers::NONE,
    }
}

fn click(app: &mut App, column: u16, row: u16) -> Option<Command> {
    app.mouse(event(MouseEventKind::Down(MouseButton::Left), column, row))
}

#[test]
fn the_wheel_scrolls_the_pane_under_it_and_keeps_the_focus() {
    let mut app = laid_out();
    app.mouse(event(MouseEventKind::ScrollDown, 50, 10));
    assert_eq!(app.content_cursor, 1);
    assert_eq!(app.entry_cursor, 0);
    assert_eq!(app.pane, Pane::Lists);
    app.mouse(event(MouseEventKind::ScrollDown, 5, 10));
    assert_eq!(app.entry_cursor, 1);
    assert_eq!(app.content_cursor, 0, "a new entry starts at the top");
    app.mouse(event(MouseEventKind::ScrollUp, 5, 10));
    assert_eq!(app.entry_cursor, 0);
    app.pane = Pane::Content;
    app.mouse(event(MouseEventKind::ScrollDown, 5, 10));
    assert_eq!(app.entry_cursor, 1);
    assert_eq!(app.pane, Pane::Content);
}

#[test]
fn the_wheel_outside_the_panes_and_outside_the_screen_does_nothing() {
    let mut app = laid_out();
    app.mouse(event(MouseEventKind::ScrollDown, 32, 10));
    app.mouse(event(MouseEventKind::ScrollDown, 100, 10));
    app.mouse(event(MouseEventKind::Moved, 5, 3));
    assert_eq!((app.entry_cursor, app.content_cursor), (0, 0));
}

#[test]
fn a_click_selects_an_entry_or_a_line_and_focuses_its_pane() {
    let mut app = laid_out();
    app.pane = Pane::Content;
    assert_eq!(click(&mut app, 5, 5), None);
    assert_eq!(app.selection(), Selection::List(crate::model::ListId(1)));
    assert_eq!(app.pane, Pane::Lists);
    click(&mut app, 50, 4);
    assert_eq!(app.pane, Pane::Content);
    assert_eq!(app.content_cursor, 3);
    click(&mut app, 5, 20);
    assert_eq!(
        app.pane,
        Pane::Lists,
        "a click below the entries focuses the pane"
    );
    assert_eq!(app.entry_cursor, 2);
    app.mouse(event(MouseEventKind::Down(MouseButton::Right), 5, 1));
    assert_eq!(app.entry_cursor, 2, "only the left button selects");
}

#[test]
fn a_click_closes_the_help_and_keeps_the_filter() {
    let mut app = laid_out();
    app.apply(Action::Help);
    app.mouse(event(MouseEventKind::ScrollDown, 50, 10));
    assert_eq!(
        app.content_cursor, 0,
        "the wheel waits while the help is open"
    );
    click(&mut app, 50, 10);
    assert_eq!(app.mode(), Mode::Normal);
    app.apply(Action::Filter);
    app.filter_key(KeyEvent::new(KeyCode::Char('e'), KeyModifiers::NONE));
    let cursor = app.entry_cursor;
    app.mouse(event(MouseEventKind::ScrollDown, 5, 10));
    assert_eq!(
        app.entry_cursor, cursor,
        "the wheel waits while the filter takes keys"
    );
    click(&mut app, 5, 5);
    assert_eq!(app.mode(), Mode::Normal);
    assert_eq!(app.entry_filter.text(), "e");
}

#[test]
fn a_click_clears_the_message() {
    let mut app = laid_out();
    type_filter(&mut app, "elbe");
    assert!(!app.status.text.is_empty());
    click(&mut app, 50, 3);
    assert!(app.status.text.is_empty());
}

#[test]
fn a_click_on_an_empty_line_selects_the_heading_after_it() {
    let mut app = laid_out();
    assert_eq!(app.content_lines()[4], ContentLine::Blank);
    click(&mut app, 40, 5);
    assert_eq!(app.pane, Pane::Content);
    assert_eq!(app.content_cursor, 5);
    assert_eq!(
        app.content_line(),
        Some(ContentLine::ClosetCategory(crate::model::ClosetCategoryId(
            2
        )))
    );
}
