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
    // Enter on a box enters it, as `i` does, and Esc leaves it.
    app.apply(Action::Enter);
    assert_eq!((app.pane, app.in_box), (Pane::Details, true));
    app.apply(Action::Back);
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

/// The app on Ridge Trail, the adventure with the shapes.
fn on_ridge() -> App {
    let mut app = app();
    app.select(2);
    app.follow_selection();
    assert_eq!(app.selected().unwrap().id, AdventureId(1));
    app
}

#[test]
fn a_reload_with_another_track_drops_its_shapes_and_keeps_the_others() {
    let mut app = on_ridge();
    app.reloaded(app.adventures.clone());
    assert!(app.shapes.contains_key(&AdventureId(1)), "the same tracks");
    // `glisr route import` in another terminal replaced the tracked track.
    let mut adventures = app.adventures.clone();
    adventures[0].tracks[1].stats.distance_m = 12_000;
    app.reloaded(adventures);
    assert!(!app.shapes.contains_key(&AdventureId(1)));
}

#[test]
fn the_marker_stays_on_a_shorter_track_after_a_reload() {
    let mut app = on_ridge();
    inside(&mut app, DetailBox::Elevation);
    app.profile_marker = 50_000;
    let mut adventures = app.adventures.clone();
    adventures[0].tracks[1].stats.distance_m = 12_000;
    app.reloaded(adventures);
    app.follow_selection();
    assert_eq!(app.marker(), Some(12_000));
}

#[test]
fn a_reload_without_the_selected_adventure_resets_the_details() {
    let mut app = on_ridge();
    inside(&mut app, DetailBox::Links);
    (app.poi_cursor, app.link_cursor, app.detail_scroll) = (1, 1, 7);
    app.map_view.steps = 2;
    // The CLI merged Ridge Trail away, so the cursor stands on another adventure.
    let rest = app.adventures[1..].to_vec();
    app.reloaded(rest);
    assert_ne!(app.selected().unwrap().id, AdventureId(1));
    assert_eq!((app.detail_box, app.in_box), (DetailBox::Map, false));
    assert_eq!(
        (app.poi_cursor, app.link_cursor, app.detail_scroll),
        (0, 0, 0)
    );
    assert_eq!(app.map_view, MapView::default());
}
