//! The list, the boxes, the layout keys, `x` and the mouse.

use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};

use super::*;

#[test]
fn the_list_has_the_two_groups_and_keeps_the_selection_over_new_adventures() {
    let mut app = app();
    let names: Vec<&str> = (0..4)
        .map(|index| app.adventure_at(index).unwrap().name.as_str())
        .collect();
    assert_eq!(
        names,
        ["Valley Walk", "Lake Loop", "Ridge Trail", "Heath Day"]
    );
    assert_eq!(app.group_count(AdventureStatus::Planned), 2);
    assert_eq!(app.group_count(AdventureStatus::Done), 2);
    app.apply(Action::Down);
    app.apply(Action::Down);
    assert_eq!(app.selected().unwrap().id, AdventureId(1));
    let mut fewer = adventures();
    fewer.remove(1);
    app.set_adventures(fewer);
    assert_eq!(app.selected().unwrap().id, AdventureId(1));
    app.apply(Action::Last);
    assert_eq!(app.selected().unwrap().name, "Heath Day");
    app.apply(Action::Down);
    assert_eq!(app.selected().unwrap().name, "Heath Day");
    app.apply(Action::First);
    app.apply(Action::Up);
    assert_eq!(app.cursor, 0);
}

#[test]
fn tab_changes_the_box_and_j_and_k_pick_a_box_in_the_trips_pane() {
    let mut app = app();
    assert_eq!(app.direction, Direction::Outbound);
    app.apply(Action::NextBox);
    assert_eq!(app.direction, Direction::Return);
    app.apply(Action::Right);
    assert_eq!(app.pane, Pane::Trips);
    app.apply(Action::Up);
    assert_eq!(app.direction, Direction::Outbound);
    app.apply(Action::Down);
    assert_eq!(app.direction, Direction::Return);
    assert_eq!(app.cursor, 0);
    app.apply(Action::Back);
    assert_eq!(app.pane, Pane::Adventures);
    app.apply(Action::Enter);
    assert_eq!(app.pane, Pane::Trips);
    app.apply(Action::Left);
    assert_eq!(app.pane, Pane::Adventures);
}

#[test]
fn the_layout_keys_the_help_and_quit() {
    let mut app = app();
    app.apply(Action::ToggleList);
    assert!(!app.panes.list_shown());
    assert_eq!(app.pane, Pane::Trips);
    app.apply(Action::Left);
    assert!(app.panes.list_shown());
    app.apply(Action::ToggleLayout);
    assert_eq!(app.panes.layout(), Layout::Minimal);
    app.apply(Action::Help);
    assert_eq!(app.mode(), Mode::Help);
    assert!(app.takes_letters());
    assert_eq!(app.apply(Action::Quit), Some(Command::Quit));
}

#[test]
fn x_asks_before_it_removes_the_trip_of_the_box() {
    let mut app = on_ridge();
    app.apply(Action::Remove);
    assert_eq!(app.overlay, None);
    assert_eq!(
        app.status.error.as_deref(),
        Some("\"Ridge Trail\" has no outbound trip")
    );
    store_trip(&mut app, ridge_trip(Direction::Outbound));
    app.apply(Action::Remove);
    assert_eq!(app.mode(), Mode::Confirm);
    let Some(Overlay::Question(question)) = &app.overlay else {
        panic!("no question");
    };
    assert_eq!(
        question.view().text,
        "Remove the outbound trip of \"Ridge Trail\"?"
    );
    assert_eq!(app.dialog_key(&key(KeyCode::Char('n'))), None);
    assert!(app.overlay.is_some());
    assert_eq!(
        app.dialog_key(&key(KeyCode::Char('y'))),
        Some(Command::Remove(AdventureId(1), Direction::Outbound))
    );
    app.apply(Action::Remove);
    assert_eq!(app.dialog_key(&key(KeyCode::Esc)), None);
    assert_eq!(app.overlay, None);
}

#[test]
fn without_adventures_the_keys_do_nothing() {
    let mut app = App::new(Vec::new(), Layout::Maximal, TimeZone::UTC);
    assert_eq!(app.apply(Action::Search), None);
    assert_eq!(app.apply(Action::OpenBahn), None);
    assert_eq!(app.apply(Action::OpenRoutes), None);
    app.apply(Action::Remove);
    assert_eq!(app.overlay, None);
    assert!(app.status.error.is_none());
    assert_eq!(app.dialog_key(&key(KeyCode::Enter)), None);
}

#[test]
fn a_click_selects_an_entry_or_a_box_and_the_wheel_moves_the_list() {
    let mut app = app();
    app.layout.adventures = Rect::new(0, 0, 30, 20);
    app.layout.entries = vec![(0, Rect::new(0, 1, 30, 2)), (2, Rect::new(0, 7, 30, 2))];
    app.layout.boxes = vec![
        (Direction::Outbound, Rect::new(31, 2, 40, 8)),
        (Direction::Return, Rect::new(31, 10, 40, 8)),
    ];
    let mouse = |kind, column, row| MouseEvent {
        kind,
        column,
        row,
        modifiers: KeyModifiers::NONE,
    };
    let click = MouseEventKind::Down(MouseButton::Left);
    app.mouse(mouse(click, 3, 8));
    assert_eq!(app.cursor, 2);
    app.mouse(mouse(click, 40, 12));
    assert_eq!(app.direction, Direction::Return);
    assert_eq!(app.pane, Pane::Trips);
    app.mouse(mouse(click, 3, 2));
    assert_eq!(app.cursor, 0);
    assert_eq!(app.pane, Pane::Adventures);
    app.mouse(mouse(MouseEventKind::ScrollDown, 3, 5));
    assert_eq!(app.cursor, 1);
    app.mouse(mouse(MouseEventKind::ScrollUp, 3, 5));
    assert_eq!(app.cursor, 0);
    app.mouse(mouse(MouseEventKind::ScrollDown, 50, 5));
    assert_eq!(app.cursor, 0);
    app.mouse(mouse(click, 80, 30));
    assert_eq!(app.cursor, 0);
}

#[test]
fn the_scroll_keeps_both_rows_of_the_selected_entry() {
    let mut app = app();
    app.rows = 4;
    app.cursor = 3;
    app.keep_cursor_visible();
    assert_eq!(app.entry_line(3), 9);
    assert_eq!(app.scroll, 7);
    app.cursor = 0;
    app.keep_cursor_visible();
    assert_eq!(app.scroll, 0);
}

#[test]
fn the_list_key_hides_the_list_and_a_second_press_shows_it_again() {
    let mut app = app();
    app.apply(Action::ToggleList);
    assert!(!app.panes.list_shown());
    app.apply(Action::ToggleList);
    assert!(app.panes.list_shown());
}
