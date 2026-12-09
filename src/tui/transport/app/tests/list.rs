//! The list: the order of the transports, the cursor over the search and the transports, the
//! scroll of the transports under the search, the panes and the mouse.

use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};

use super::*;
use crate::tui::transport::keys::Action;

#[test]
fn the_coming_transports_come_first_by_departure_then_the_past_ones_latest_first() {
    let app = app();
    assert_eq!(listed(&app), [1, 3, 4, 5]);
    assert!(app.on_search());
    assert_eq!(app.selected_transport(), None);
}

#[test]
fn a_reload_keeps_the_cursor_on_its_transport_and_a_removal_keeps_the_place() {
    let mut app = app();
    app.select_transport(TransportId(3));
    assert_eq!(app.cursor, 2);
    let mut trips = app.transports.clone();
    trips.retain(|transport| transport.id != TransportId(1));
    app.set_transports(trips.clone());
    assert_eq!(app.selected_transport().unwrap().id, TransportId(3));
    assert_eq!(app.cursor, 1);
    trips.retain(|transport| transport.id != TransportId(3));
    app.set_transports(trips);
    assert_eq!(app.selected_transport().unwrap().id, TransportId(4));
    app.set_transports(Vec::new());
    assert!(app.on_search());
}

#[test]
fn j_and_k_move_over_the_search_and_the_transports_and_the_ends_stop_them() {
    let mut app = app();
    app.apply(Action::Up);
    assert!(app.on_search());
    app.apply(Action::Down);
    assert_eq!(app.selected_transport().unwrap().id, TransportId(1));
    app.apply(Action::Last);
    assert_eq!(app.selected_transport().unwrap().id, TransportId(5));
    app.apply(Action::Down);
    assert_eq!(app.selected_transport().unwrap().id, TransportId(5));
    app.apply(Action::First);
    assert!(app.on_search());
}

#[test]
fn the_scroll_follows_the_cursor_and_the_search_does_not_scroll() {
    let mut app = app();
    app.rows = 4;
    app.apply(Action::Last);
    assert_eq!(app.scroll, 4);
    app.apply(Action::Up);
    assert_eq!(app.scroll, 4);
    app.apply(Action::Up);
    assert_eq!(app.scroll, 2);
    app.apply(Action::Up);
    assert_eq!(app.scroll, 0);
    app.apply(Action::First);
    assert_eq!(app.scroll, 0);
}

#[test]
fn the_panes_change_with_l_h_tab_esc_and_enter() {
    let mut app = app();
    app.apply(Action::Right);
    assert_eq!(app.pane, Pane::Detail);
    app.apply(Action::Left);
    assert_eq!(app.pane, Pane::List);
    app.apply(Action::NextPane);
    assert_eq!(app.pane, Pane::Detail);
    app.apply(Action::NextPane);
    assert_eq!(app.pane, Pane::List);
    app.apply(Action::Down);
    app.apply(Action::Enter);
    assert_eq!(app.pane, Pane::Detail);
    assert_eq!(app.apply(Action::Enter), None);
    app.apply(Action::Back);
    assert_eq!(app.pane, Pane::List);
    app.apply(Action::ToggleList);
    assert_eq!(app.pane, Pane::Detail);
    app.apply(Action::ToggleList);
    app.apply(Action::ToggleLayout);
    assert_eq!(app.panes.layout(), Layout::Minimal);
}

#[test]
fn the_help_quit_and_the_modes() {
    let mut app = app();
    assert_eq!(app.apply(Action::Quit), Some(Command::Quit));
    assert_eq!(app.mode(), Mode::Normal);
    assert!(!app.takes_letters());
    app.apply(Action::Help);
    assert_eq!(app.mode(), Mode::Help);
    assert!(app.takes_letters());
    for (overlay, mode) in [
        (Overlay::Commands, Mode::Help),
        (
            Overlay::Command(CommandLine::new(crate::tui::tabs::Tab::Transport)),
            Mode::Command,
        ),
        (Overlay::Search, Mode::Edit),
    ] {
        app.overlay = Some(overlay);
        assert_eq!(app.mode(), mode);
        assert!(!mode.name().is_empty());
    }
    for mode in [Mode::Normal, Mode::Confirm, Mode::Pick] {
        assert!(!mode.name().is_empty());
    }
}

fn click(app: &mut App, kind: MouseEventKind, column: u16, row: u16) {
    app.mouse(MouseEvent {
        kind,
        column,
        row,
        modifiers: KeyModifiers::NONE,
    });
}

#[test]
fn a_click_selects_the_search_a_transport_or_a_result_and_the_wheel_moves() {
    let mut app = app();
    app.layout.list = Rect::new(0, 0, 30, 20);
    app.layout.search = Rect::new(0, 0, 30, 2);
    app.layout.entries = vec![(1, Rect::new(0, 3, 30, 2)), (2, Rect::new(0, 5, 30, 2))];
    app.layout.detail = Rect::new(30, 0, 50, 20);
    app.layout.results = vec![(0, Rect::new(30, 2, 50, 1)), (1, Rect::new(30, 3, 50, 1))];
    let left = MouseEventKind::Down(MouseButton::Left);
    click(&mut app, left, 2, 6);
    assert_eq!(app.cursor, 2);
    click(&mut app, MouseEventKind::ScrollDown, 2, 6);
    assert_eq!(app.cursor, 3);
    click(&mut app, MouseEventKind::ScrollUp, 2, 6);
    assert_eq!(app.cursor, 2);
    click(&mut app, left, 2, 1);
    assert!(app.on_search());
    app.results = Some(Results {
        edges: Neighbours::default(),
        search: list_search(),
        found: vec![found("2026-05-18T06:12:00Z", "2026-05-18T08:00:00Z"); 3],
        cursor: 0,
    });
    click(&mut app, left, 40, 3);
    assert_eq!(app.pane, Pane::Detail);
    assert_eq!(app.results.as_ref().unwrap().cursor, 1);
    click(&mut app, MouseEventKind::ScrollDown, 40, 10);
    assert_eq!(app.results.as_ref().unwrap().cursor, 2);
    click(&mut app, MouseEventKind::ScrollUp, 40, 10);
    assert_eq!(app.results.as_ref().unwrap().cursor, 1);
    app.pane = Pane::List;
    click(&mut app, left, 40, 15);
    assert_eq!(app.pane, Pane::Detail);
    click(&mut app, MouseEventKind::Moved, 40, 15);
    assert_eq!(app.cursor, 0);
}
