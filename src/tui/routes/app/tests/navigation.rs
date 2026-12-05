//! The cursor in the list, the focus, and the cursor and the scroll below the map.

use super::*;

#[test]
fn the_cursor_moves_over_both_groups_and_stops_at_the_ends() {
    let mut app = app();
    app.apply(Action::Up);
    assert_eq!(app.cursor, 0);
    app.apply(Action::Down);
    app.apply(Action::Down);
    assert_eq!(
        app.selected().map(|adventure| adventure.id),
        Some(AdventureId(1))
    );
    app.apply(Action::Last);
    app.apply(Action::Down);
    assert_eq!(app.cursor, 3);
    app.apply(Action::HalfPageUp);
    assert_eq!(app.cursor, 2);
    app.apply(Action::First);
    app.apply(Action::HalfPageDown);
    assert_eq!(app.cursor, 1);
}

#[test]
fn a_new_adventure_shows_its_details_from_the_top() {
    let mut app = app();
    app.detail_scroll = 3;
    app.apply(Action::Down);
    assert_eq!(app.detail_scroll, 0);
}

#[test]
fn enter_gives_the_details_the_focus_and_esc_takes_it_back() {
    let mut app = app();
    app.apply(Action::Enter);
    assert_eq!(app.pane, Pane::Details);
    app.apply(Action::Back);
    assert_eq!(app.pane, Pane::Adventures);
    app.apply(Action::Right);
    assert_eq!(app.pane, Pane::Details);
    app.apply(Action::Left);
    assert_eq!(app.pane, Pane::Adventures);
    let mut empty = App::new(Vec::new(), Layout::Maximal);
    empty.apply(Action::Enter);
    assert_eq!(empty.pane, Pane::Adventures);
}

#[test]
fn ctrl_d_and_ctrl_u_scroll_the_column_of_the_details() {
    let mut app = app();
    app.select(2);
    app.pane = Pane::Details;
    app.detail_rows = 4;
    app.detail_lines = 10;
    app.apply(Action::HalfPageDown);
    assert_eq!(app.detail_scroll, 2);
    app.apply(Action::HalfPageDown);
    app.apply(Action::HalfPageDown);
    assert_eq!(app.detail_scroll, 6, "the scroll stops at the last line");
    app.apply(Action::HalfPageUp);
    assert_eq!(app.detail_scroll, 4);
    assert!(
        !app.detail_follow,
        "a scroll keeps the lines where they are"
    );
    // Enter on a box does nothing in normal mode.
    app.apply(Action::Enter);
    assert_eq!((app.pane, app.in_box), (Pane::Details, false));
    // A new adventure starts its details at the top.
    app.detail_box = DetailBox::Links;
    app.select(0);
    assert_eq!((app.detail_box, app.detail_scroll), (DetailBox::Map, 0));
    app.pane = Pane::Adventures;
    assert_eq!(app.focused_box(), None, "the list has no focused box");
}

#[test]
fn the_list_scrolls_to_show_both_rows_and_the_heading_of_a_group() {
    let mut app = app();
    app.rows = 4;
    app.select(2);
    // The first done entry sits on lines 7 and 8, and its heading on line 6.
    assert_eq!(app.scroll, 5);
    // The last entry sits on lines 9 and 10.
    app.select(3);
    assert_eq!(app.scroll, 7);
    app.select(0);
    assert_eq!(app.scroll, 0);
}

#[test]
fn tab_without_a_selected_adventure_changes_only_the_view() {
    let mut app = app();
    app.set_filter("no such adventure");
    assert!(app.selected().is_none());
    let view = app.view;
    app.apply(Action::NextView);
    assert_ne!(app.view, view);
    assert_eq!(app.poi_cursor, 0);
}
