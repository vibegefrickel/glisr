//! The two groups of the list and their lines.

use super::*;

fn names(app: &App) -> Vec<&str> {
    (0..app.order.len())
        .filter_map(|index| app.adventure_at(index))
        .map(|adventure| adventure.name.as_str())
        .collect()
}

#[test]
fn the_planned_group_comes_first_by_date_then_the_done_group_latest_first() {
    let app = app();
    assert_eq!(
        names(&app),
        ["Valley Walk", "Lake Loop", "Ridge Trail", "Heath Day"]
    );
    assert_eq!(app.planned, 2);
    assert_eq!(app.group_count(Status::Planned), 2);
    assert_eq!(app.group_count(Status::Done), 2);
}

#[test]
fn the_lines_hold_the_headings_the_entries_and_the_rule() {
    let app = app();
    let lines = app.lines();
    assert_eq!(lines.len(), 11);
    assert_eq!(lines[0], Line::Heading(Status::Planned));
    assert_eq!(lines[1], Line::Entry { index: 0, row: 0 });
    assert_eq!(lines[4], Line::Entry { index: 1, row: 1 });
    assert_eq!(lines[5], Line::Rule);
    assert_eq!(lines[6], Line::Heading(Status::Done));
    assert_eq!(lines[7], Line::Entry { index: 2, row: 0 });
    for index in 0..app.order.len() {
        assert_eq!(
            lines[app.entry_line(index)],
            Line::Entry { index, row: 0 },
            "{index}"
        );
    }
}

#[test]
fn an_empty_store_has_two_empty_groups() {
    let app = App::new(Vec::new(), Layout::Maximal);
    assert_eq!(app.selected(), None);
    assert_eq!(app.lines().len(), 3);
}
