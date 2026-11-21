//! The moves in both panes, the focus, the scroll, `Enter`, `t`, `B` and the help.

use super::*;

#[test]
fn the_left_pane_lists_the_fixed_entries_then_the_starred_lists() {
    let app = app();
    assert_eq!(
        app.entries,
        [
            Selection::Closet,
            Selection::Lists,
            Selection::List(ListId(1)),
            Selection::List(ListId(2)),
            Selection::List(ListId(3)),
        ]
    );
    assert_eq!(app.starred, 2);
    assert_eq!(app.selection(), Selection::Closet);
    assert_eq!(app_without_stars().starred, 0);
}

#[test]
fn j_and_k_move_through_the_entries_and_stop_at_the_ends() {
    let mut app = app();
    app.apply(Action::Up);
    assert_eq!(app.entry_cursor, 0);
    for expected in [1, 2, 3, 4, 4] {
        app.apply(Action::Down);
        assert_eq!(app.entry_cursor, expected);
    }
    assert_eq!(app.selection(), Selection::List(ListId(3)));
    assert_eq!(app.selected_list().unwrap().name, "Winter overnighter");
    app.apply(Action::First);
    assert_eq!(app.selection(), Selection::Closet);
    assert!(app.selected_list().is_none());
    app.apply(Action::Last);
    assert_eq!(app.entry_cursor, 4);
}

#[test]
fn the_focus_moves_with_l_enter_h_tab_and_esc() {
    let mut app = app();
    app.apply(Action::Right);
    assert_eq!(app.pane, Pane::Content);
    app.apply(Action::Left);
    assert_eq!(app.pane, Pane::Lists);
    app.apply(Action::Left);
    assert_eq!(app.pane, Pane::Lists, "h in the left pane does nothing");
    app.apply(Action::Enter);
    assert_eq!(app.pane, Pane::Content);
    app.apply(Action::OtherPane);
    assert_eq!(app.pane, Pane::Lists);
    app.apply(Action::OtherPane);
    assert_eq!(app.pane, Pane::Content);
    assert_eq!(app.apply(Action::Back), None);
    assert_eq!(app.pane, Pane::Lists);
    assert_eq!(app.apply(Action::Back), Some(Command::Quit));
    assert_eq!(app.apply(Action::Quit), Some(Command::Quit));
    app.pane = Pane::Content;
    assert_eq!(
        app.apply(Action::Right),
        None,
        "l in the right pane does nothing"
    );
    assert_eq!(app.pane, Pane::Content);
}

#[test]
fn the_cursor_of_a_list_moves_over_the_headings_and_the_rows() {
    let mut app = app_on(Selection::List(ListId(1)));
    app.pane = Pane::Content;
    app.content_drawn(20, 15);
    assert_eq!(
        app.content_lines().len(),
        15,
        "the note and an empty line come first"
    );
    assert_eq!(
        app.content_line(),
        Some(ContentLine::Category(CategoryId(11)))
    );
    app.apply(Action::Down);
    assert_eq!(
        app.content_line(),
        Some(ContentLine::Row(CategoryId(11), RowId(1101)))
    );
    assert_eq!(app.selected_category(), Some(CategoryId(11)));
    for _ in 0..4 {
        app.apply(Action::Down);
    }
    assert_eq!(
        app.content_line(),
        Some(ContentLine::Row(CategoryId(12), RowId(1204)))
    );
    assert_eq!(app.selected_category(), Some(CategoryId(12)));
    app.apply(Action::Up);
    assert_eq!(
        app.content_line(),
        Some(ContentLine::Category(CategoryId(12)))
    );
    app.apply(Action::Up);
    assert_eq!(
        app.content_line(),
        Some(ContentLine::Row(CategoryId(11), RowId(1103))),
        "the cursor steps over the empty line"
    );
    app.apply(Action::Last);
    assert_eq!(app.content_cursor, 14);
    app.apply(Action::Down);
    assert_eq!(app.content_cursor, 14, "the cursor stops at the last row");
    app.apply(Action::First);
    assert_eq!(
        app.content_cursor, 2,
        "gg goes to the first heading below the note"
    );
    app.apply(Action::Up);
    assert_eq!(app.content_cursor, 2, "k never goes onto the note");
}

#[test]
fn the_closet_and_the_lists_table_have_no_selected_category() {
    let mut app = app();
    app.pane = Pane::Content;
    assert_eq!(
        app.content_line(),
        Some(ContentLine::ClosetCategory(ClosetCategoryId(1)))
    );
    app.apply(Action::Down);
    assert_eq!(app.content_line(), Some(ContentLine::Item(ItemId(1))));
    assert_eq!(app.selected_category(), None);
    let lists = app_on(Selection::Lists);
    assert_eq!(lists.content_line(), Some(ContentLine::List(ListId(1))));
    assert_eq!(lists.selected_category(), None);
}

#[test]
fn a_new_entry_shows_its_content_from_the_top() {
    let mut app = app();
    app.pane = Pane::Content;
    app.content_rows = 3;
    app.apply(Action::Last);
    assert_eq!((app.content_cursor, app.content_scroll), (12, 10));
    app.pane = Pane::Lists;
    app.apply(Action::Down);
    assert_eq!((app.content_cursor, app.content_scroll), (0, 0));
    app.apply(Action::Up);
    app.select_entry(0);
    assert_eq!(app.selection(), Selection::Closet);
}

#[test]
fn the_scroll_keeps_the_cursor_of_the_right_pane_in_view() {
    let mut app = app_on(Selection::List(ListId(1)));
    app.pane = Pane::Content;
    app.content_drawn(4, 15);
    for _ in 0..5 {
        app.apply(Action::Down);
    }
    assert_eq!(
        app.content_line(),
        Some(ContentLine::Row(CategoryId(12), RowId(1204)))
    );
    assert_eq!(
        (app.content_cursor, app.content_scroll),
        (8, 5),
        "the scroll counts the note and the empty lines"
    );
    app.apply(Action::First);
    assert_eq!(app.content_scroll, 0);
}

#[test]
fn a_draw_with_fewer_lines_moves_the_cursor_back() {
    let mut app = app();
    app.content_cursor = 10;
    app.content_drawn(0, 3);
    assert_eq!(app.content_rows, 1, "a pane of 0 rows counts as one row");
    assert_eq!((app.content_cursor, app.content_scroll), (2, 2));
    app.content_drawn(5, 0);
    assert_eq!(app.content_cursor, 0);
}

#[test]
fn only_the_lists_under_the_starred_lists_scroll() {
    let mut library = library();
    for id in 10..20 {
        library
            .lists
            .push(list(id, &format!("Day hike {id}"), false, Vec::new()));
    }
    let mut app = App::new(library, Layout::Maximal);
    app.entry_rows = 3;
    app.apply(Action::Down);
    app.apply(Action::Down);
    assert_eq!(app.entry_scroll, 0, "a starred list does not scroll");
    for _ in 0..6 {
        app.apply(Action::Down);
    }
    // Entry 8 is the fifth list below the 4 pinned entries, so the view starts at the third.
    assert_eq!((app.entry_cursor, app.entry_scroll), (8, 2));
    app.entry_list = EntryList::Compact;
    app.keep_entry_visible();
    assert_eq!(app.entry_scroll, 6, "a compact list counts every entry");
}

#[test]
fn enter_on_a_row_of_the_lists_table_opens_the_list() {
    let mut app = app_on(Selection::Lists);
    app.pane = Pane::Content;
    app.apply(Action::Down);
    assert_eq!(app.content_line(), Some(ContentLine::List(ListId(3))));
    app.apply(Action::Enter);
    assert_eq!(app.selection(), Selection::List(ListId(3)));
    assert_eq!(app.pane, Pane::Content);
    assert_eq!(
        app.content_cursor, 2,
        "the cursor starts on the heading below the note"
    );
    app.apply(Action::Enter);
    assert_eq!(
        app.selection(),
        Selection::List(ListId(3)),
        "Enter on a heading does nothing"
    );
}

#[test]
fn enter_on_a_list_that_the_filter_hides_clears_the_filter() {
    let mut app = app();
    type_filter(&mut app, "elbe");
    assert_eq!(app.entries.len(), 3);
    app.select(Selection::List(ListId(3)));
    assert!(app.entry_filter.is_empty());
    assert_eq!(app.selection(), Selection::List(ListId(3)));
    app.select(Selection::List(ListId(99)));
    assert_eq!(
        app.selection(),
        Selection::List(ListId(3)),
        "an unknown list keeps the cursor"
    );
}

#[test]
fn t_cycles_the_measure_of_a_list_in_both_panes() {
    let mut app = app_on(Selection::List(ListId(1)));
    app.apply(Action::NextMeasure);
    assert_eq!(app.measure, Measure::Base);
    app.pane = Pane::Content;
    app.apply(Action::NextMeasure);
    assert_eq!(app.measure, Measure::Worn);
}

#[test]
fn t_does_nothing_in_the_closet_and_the_lists_table() {
    for selection in [Selection::Closet, Selection::Lists] {
        let mut app = app_on(selection);
        app.apply(Action::NextMeasure);
        app.pane = Pane::Content;
        app.apply(Action::NextMeasure);
        assert_eq!(app.measure, Measure::Total, "{selection:?}");
    }
}

#[test]
fn b_toggles_the_layout() {
    let mut app = app();
    app.apply(Action::ToggleLayout);
    assert_eq!(app.panes.layout(), Layout::Minimal);
    app.apply(Action::ToggleLayout);
    assert_eq!(app.panes.layout(), Layout::Maximal);
}

#[test]
fn ctrl_b_hides_the_left_pane_in_minimal_and_a_move_to_it_shows_it_again() {
    let mut app = app();
    app.apply(Action::ToggleList);
    assert!(!app.panes.list_shown());
    assert_eq!(app.panes.layout(), Layout::Minimal);
    assert_eq!(app.pane, Pane::Content, "the right pane takes the focus");
    app.apply(Action::ToggleList);
    assert!(app.panes.list_shown());
    assert_eq!(app.panes.layout(), Layout::Maximal);

    app.apply(Action::ToggleList);
    app.apply(Action::Left);
    assert_eq!(app.pane, Pane::Lists);
    assert!(app.panes.list_shown(), "h shows the left pane again");
    assert_eq!(app.panes.layout(), Layout::Maximal);
}

#[test]
fn the_help_takes_the_next_key() {
    let mut app = app();
    app.apply(Action::Help);
    assert_eq!(app.mode(), Mode::Help);
    assert_eq!(Mode::Help.letter(), 'H');
    assert_eq!(app.apply(Action::Quit), None, "q closes the help only");
    assert_eq!(app.mode(), Mode::Normal);
    assert_eq!(app.entry_cursor, 0);
}

#[test]
fn the_status_clears_its_text_and_its_error() {
    let mut app = app();
    app.status.text = "a notice".to_owned();
    app.status.error = Some("an error".to_owned());
    app.status.clear();
    assert!(app.status.text.is_empty());
    assert_eq!(app.status.error, None);
}
