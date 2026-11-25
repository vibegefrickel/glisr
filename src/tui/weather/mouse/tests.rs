//! The wheel and the click on a fixed screen layout: the places at the left, the weather at the
//! right.

use ratatui::layout::Rect;
use tuilibr::cells;

use super::*;
use crate::tui::weather::app::{
    Mode, Pane,
    tests::{app_with_forecasts, places},
};

fn laid_out() -> App {
    let mut app = app_with_forecasts();
    app.mouse.layout = ScreenLayout {
        screen: Rect::new(0, 0, 80, 26),
        places: Rect::new(1, 1, 30, 22),
        weather: Rect::new(33, 1, 46, 22),
        entries: (0..4)
            .map(|index| (index, Rect::new(1, 1 + cells::to_u16(index) * 2, 30, 2)))
            .collect(),
    };
    app.bands_drawn(12, 3);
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
    assert_eq!(app.band(), 1);
    assert_eq!(app.place_cursor, 0);
    assert_eq!(app.pane, Pane::Places);
    app.mouse(event(MouseEventKind::ScrollDown, 5, 10));
    assert_eq!(app.place_cursor, 1);
    assert_eq!(app.band(), 0, "a new place starts today");
    app.mouse(event(MouseEventKind::ScrollUp, 5, 10));
    assert_eq!(app.place_cursor, 0);
    app.pane = Pane::Weather;
    app.mouse(event(MouseEventKind::ScrollDown, 5, 10));
    assert_eq!(app.place_cursor, 1);
    assert_eq!(app.pane, Pane::Weather);
}

#[test]
fn the_wheel_outside_the_panes_and_outside_the_screen_does_nothing() {
    let mut app = laid_out();
    app.mouse(event(MouseEventKind::ScrollDown, 32, 10));
    app.mouse(event(MouseEventKind::ScrollDown, 100, 10));
    app.mouse(event(MouseEventKind::Moved, 5, 3));
    assert_eq!((app.place_cursor, app.band()), (0, 0));
}

#[test]
fn a_click_selects_a_place_or_focuses_the_weather() {
    let mut app = laid_out();
    app.pane = Pane::Weather;
    assert_eq!(click(&mut app, 5, 5), None);
    assert_eq!(app.place_cursor, 2);
    assert_eq!(app.pane, Pane::Places);
    click(&mut app, 50, 10);
    assert_eq!(app.pane, Pane::Weather);
    assert_eq!(app.place_cursor, 2);
    click(&mut app, 5, 20);
    assert_eq!(
        app.pane,
        Pane::Places,
        "a click below the entries focuses the pane"
    );
    assert_eq!(app.place_cursor, 2);
    app.mouse(event(MouseEventKind::Down(MouseButton::Right), 5, 1));
    assert_eq!(app.place_cursor, 2, "only the left button selects");
}

#[test]
fn a_click_on_an_entry_that_left_the_list_selects_nothing() {
    let mut app = laid_out();
    // The last draw had 4 entries. A remove before the next draw leaves 3.
    app.keep_selection(|app| {
        app.places.pop();
    });
    assert_eq!(app.order.len(), 3);
    click(&mut app, 5, 7);
    assert!(app.place_cursor < app.order.len());
    assert!(app.selected_place().is_some());
}

#[test]
fn a_click_closes_the_help_and_keeps_the_filter() {
    let mut app = laid_out();
    app.apply(Action::Help);
    app.mouse(event(MouseEventKind::ScrollDown, 50, 10));
    assert_eq!(app.band(), 0, "the wheel waits while the help is open");
    click(&mut app, 50, 10);
    assert_eq!(app.mode(), Mode::Normal);
    app.apply(Action::Filter);
    app.filter_key(KeyEvent::new(KeyCode::Char('t'), KeyModifiers::NONE));
    click(&mut app, 5, 5);
    assert_eq!(app.mode(), Mode::Normal);
    assert_eq!(app.filter.text(), "t");
}

#[test]
fn a_dialog_ignores_the_wheel_and_the_click() {
    for action in [Action::Add, Action::Rename, Action::Remove] {
        let mut app = laid_out();
        app.apply(action);
        assert!(app.in_dialog(), "{action:?}");
        app.status.text = "kept".to_owned();
        let (pane, selected) = (app.pane, app.selected_place().cloned());
        assert_eq!(click(&mut app, 5, 5), None);
        app.mouse(event(MouseEventKind::ScrollDown, 50, 10));
        assert_eq!(
            (app.pane, app.selected_place().cloned()),
            (pane, selected),
            "{action:?}"
        );
        assert_eq!(app.band(), 0);
        assert!(app.in_dialog());
        assert_eq!(app.status.text, "kept", "{action:?}");
    }
}

#[test]
fn a_click_outside_a_dialog_clears_the_status() {
    let mut app = laid_out();
    app.status.text = "old".to_owned();
    click(&mut app, 5, 5);
    assert!(app.status.text.is_empty());
}

#[test]
fn the_layout_is_empty_before_the_first_draw() {
    let mut app = App::new(places(), crate::tui::weather::frame::Layout::Maximal);
    assert_eq!(click(&mut app, 1, 1), None);
    assert_eq!(app.pane, Pane::Places);
}
