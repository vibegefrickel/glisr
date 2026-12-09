//! The empty states, the bar, the help, the minimal and short layouts, and the map next to the
//! profile.

use super::*;

#[test]
fn an_empty_store_and_a_filter_without_a_match_show_a_note() {
    let mut empty = App::new(Vec::new(), frame::Layout::Maximal);
    let text = screen(&drawn(&mut empty, 100, 20));
    assert!(text.contains("No adventures yet. a adds one"), "{text}");
    let mut app = app();
    app.set_filter("nothing");
    let text = screen(&drawn(&mut app, 100, 20));
    assert!(text.contains("No adventure matches the filter."), "{text}");
}

#[test]
fn the_bar_names_the_adventure_and_the_message_row_shows_the_filter() {
    let mut app = on_ridge();
    let lines = rows(&drawn(&mut app, 100, 34));
    assert!(lines[32].contains(" NORMAL "), "{}", lines[32]);
    assert!(lines[32].contains("Ridge Trail"), "{}", lines[32]);
    app.apply(Action::Filter);
    app.filter_key(crossterm::event::KeyEvent::from(
        crossterm::event::KeyCode::Char('v'),
    ));
    let lines = rows(&drawn(&mut app, 100, 34));
    assert!(lines[32].contains(" FILTER "), "{}", lines[32]);
    assert!(lines[33].starts_with(" /v"), "{}", lines[33]);
    app.overlay = None;
    app.status.error = Some("The tracked track does not load".to_owned());
    let lines = rows(&drawn(&mut app, 100, 34));
    assert!(
        lines[33].contains("The tracked track does not load"),
        "{}",
        lines[33]
    );
}

#[test]
fn the_help_shows_over_the_panes() {
    let mut app = on_ridge();
    app.apply(Action::Help);
    let text = screen(&drawn(&mut app, 100, 34));
    assert!(text.contains("Routes keys"), "{text}");
}

#[test]
fn the_minimal_layout_has_a_divider_and_no_boxes() {
    let mut app = on_ridge();
    app.apply(Action::ToggleLayout);
    let text = screen(&drawn(&mut app, 100, 34));
    assert!(!text.contains("Adventures"), "{text}");
    assert!(text.contains("Planned"), "{text}");
    assert!(text.contains("Ridge Trail"), "{text}");
}

#[test]
fn a_short_pane_keeps_the_header_and_a_small_map_box_in_the_column() {
    let mut app = on_ridge();
    let rows = rows(&drawn(&mut app, 100, 14));
    assert!(rows.join("\n").contains("18–20 May 2026"), "{rows:#?}");
    // The box of the map keeps four rows of dots and scrolls with the column.
    let (top, bottom) = box_rows(&rows, "Map").unwrap_or_else(|| panic!("{rows:#?}"));
    assert_eq!(bottom - top, 5, "{rows:#?}");
}

#[test]
fn inside_the_map_the_map_box_fills_the_pane_below_the_header() {
    let mut app = on_ridge();
    let before = rows(&drawn(&mut app, 120, 50));
    let (top, bottom) = box_rows(&before, "Map").unwrap();
    app.apply(Action::Enter);
    app.focus(DetailBox::Map);
    app.apply(Action::EnterBox);
    let inside = rows(&drawn(&mut app, 120, 50));
    let (inside_top, inside_bottom) = box_rows(&inside, "Map").unwrap();
    assert_eq!(inside_top, top, "the header stays: {inside:#?}");
    // The last row of the pane, above its border, is the bottom border of the map.
    assert_eq!(inside_bottom, inside.len() - 4, "{inside:#?}");
    assert!(inside_bottom > bottom, "{inside:#?}");
    assert!(!inside.join("\n").contains("╭─ Elevation "), "{inside:#?}");
    // Esc gives the map its normal rows again.
    app.apply(Action::Back);
    assert_eq!(
        box_rows(&rows(&drawn(&mut app, 120, 50)), "Map"),
        Some((top, bottom))
    );
}

#[test]
fn the_marker_draws_a_red_line_in_the_profile_and_a_red_dot_on_the_map() {
    let mut app = on_ridge();
    app.apply(Action::Enter);
    app.focus(DetailBox::Elevation);
    app.apply(Action::EnterBox);
    for _ in 0..5 {
        app.apply(Action::Right);
    }
    let terminal = drawn(&mut app, 120, 60);
    let text = screen(&terminal);
    assert!(text.contains("╭─ Elevation profile "), "{text}");
    assert!(text.contains("┃ km 5.0 · "), "{text}");
    let red = |symbol: &str| {
        terminal
            .backend()
            .buffer()
            .content()
            .iter()
            .filter(|cell| cell.symbol() == symbol && cell.style().fg == Some(MARKER_COLOR))
            .count()
    };
    // The line runs through each row of the curves, below the km of the marker.
    assert!(red("┃") > 3, "{text}");
    assert_eq!(red("●"), 1, "{text}");
    app.apply(Action::Back);
    let text = screen(&drawn(&mut app, 120, 60));
    assert!(!text.contains("┃ km") && !text.contains('●'), "{text}");
}

#[test]
fn no_size_of_the_screen_panics() {
    for width in (0..70).step_by(3) {
        for height in 0..24 {
            let mut app = on_ridge();
            drawn(&mut app, width, height);
            app.apply(Action::Enter);
            app.apply(Action::Last);
            drawn(&mut app, width, height);
        }
    }
}

#[test]
fn the_map_leaves_the_profile_its_rows() {
    // A profile of one legend line takes 13 rows, and 7 rows at least.
    let profile = (13, 7);
    assert_eq!(details::map_rows(34, 28, profile), 15);
    assert_eq!(details::map_rows(44, 38, profile), 25);
    assert_eq!(details::map_rows(60, 54, profile), 40, "two thirds at most");
    assert_eq!(
        details::map_rows(26, 20, profile),
        12,
        "the map keeps 12 rows"
    );
    assert_eq!(
        details::map_rows(24, 18, profile),
        11,
        "the profile keeps its fewest rows"
    );
    assert_eq!(
        details::map_rows(12, 6, profile),
        6,
        "a short pane keeps a map box of four rows and its borders"
    );
}

#[test]
fn a_scroll_into_the_map_moves_it_up_one_row() {
    let mut app = on_ridge();
    let whole = rows(&drawn(&mut app, 100, 34));
    // Below the full header, the column starts with the top border of the map box.
    app.detail_scroll = 1;
    let cut = rows(&drawn(&mut app, 100, 34));
    assert_eq!(app.detail_scroll, 1);
    let (top, bottom) = box_rows(&whole, "Map").unwrap();
    assert_eq!(top, 6);
    assert!(bottom > 15, "{bottom}");
    assert_eq!(
        box_rows(&cut, "Map"),
        None,
        "the top border of the map is cut"
    );
    // The details pane takes the right part of each row. The rows 1 to 5 are the header with
    // its rule, which does not scroll.
    let tail = |row: &String| {
        let cells: Vec<char> = row.chars().collect();
        cells[cells.len() - 64..].iter().collect::<String>()
    };
    for row in top + 1..=bottom {
        assert_eq!(tail(&cut[row - 1]), tail(&whole[row]), "row {row}");
    }
}
