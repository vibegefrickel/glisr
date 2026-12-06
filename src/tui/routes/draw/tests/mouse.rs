//! The mouse on the areas of the last draw.

use crossterm::event::{KeyModifiers, MouseButton, MouseEvent, MouseEventKind};

use super::*;

fn event(kind: MouseEventKind, column: u16, row: u16) -> MouseEvent {
    MouseEvent {
        kind,
        column,
        row,
        modifiers: KeyModifiers::NONE,
    }
}

fn click(app: &mut App, column: u16, row: u16) {
    app.mouse(event(MouseEventKind::Down(MouseButton::Left), column, row));
}

#[test]
fn a_click_selects_an_adventure_or_focuses_the_details() {
    let mut app = app();
    drawn(&mut app, 100, 34);
    // The entry of the done trip with both tracks starts on row 8.
    click(&mut app, 5, 9);
    assert_eq!(app.cursor, 2);
    click(&mut app, 60, 20);
    assert_eq!(app.pane, Pane::Details);
    click(&mut app, 5, 2);
    assert_eq!((app.cursor, app.pane), (0, Pane::Adventures));
}

#[test]
fn a_click_below_the_entries_leaves_the_box_as_h_does() {
    let mut app = on_ridge();
    drawn(&mut app, 100, 34);
    app.pane = Pane::Details;
    app.detail_box = DetailBox::Links;
    app.in_box = true;
    // The list ends on row 11, and its pane on row 30.
    click(&mut app, 5, 25);
    assert_eq!(app.pane, Pane::Adventures);
    app.apply(Action::Right);
    assert_eq!(app.inside_box(), None);
}

#[test]
fn the_wheel_scrolls_the_pane_under_it_and_keeps_the_focus() {
    let mut app = on_ridge();
    drawn(&mut app, 100, 34);
    app.mouse(event(MouseEventKind::ScrollDown, 60, 30));
    assert_eq!(app.detail_scroll, 1);
    app.mouse(event(MouseEventKind::ScrollDown, 60, 30));
    app.mouse(event(MouseEventKind::ScrollUp, 60, 30));
    assert_eq!(app.detail_scroll, 1);
    assert_eq!(
        app.detail_box,
        DetailBox::Map,
        "the wheel leaves the focus of the details"
    );
    assert_eq!(app.pane, Pane::Adventures);
    app.mouse(event(MouseEventKind::ScrollDown, 5, 5));
    assert_eq!(app.cursor, 3);
    app.mouse(event(MouseEventKind::ScrollUp, 5, 5));
    assert_eq!(app.cursor, 2);
}

#[test]
fn the_help_closes_on_a_click_and_the_filter_ignores_the_mouse() {
    let mut app = on_ridge();
    drawn(&mut app, 100, 34);
    app.apply(Action::Help);
    app.mouse(event(MouseEventKind::ScrollDown, 5, 5));
    assert!(app.waits_for_a_key());
    click(&mut app, 5, 5);
    assert!(!app.waits_for_a_key());
    app.apply(Action::Filter);
    click(&mut app, 5, 2);
    assert_eq!(app.cursor, 2);
    app.overlay = None;
    click(&mut app, 500, 500);
    app.mouse(event(MouseEventKind::Moved, 5, 2));
    assert_eq!(app.cursor, 2);
}

#[test]
fn the_wheel_and_a_click_on_the_status_bar_change_nothing() {
    let mut app = on_ridge();
    let rows = rows(&drawn(&mut app, 100, 34));
    assert!(rows[33].contains("a add · R rename"), "{}", rows[33]);
    app.mouse(event(MouseEventKind::ScrollDown, 30, 33));
    app.mouse(event(MouseEventKind::ScrollUp, 30, 33));
    click(&mut app, 30, 33);
    assert_eq!(app.cursor, 2);
    assert_eq!(app.detail_scroll, 0);
    assert_eq!(app.pane, Pane::Adventures);
}
