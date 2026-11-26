//! The whole screen: the frame of both layouts, the dim pane without the focus, the status bar,
//! the message row and the help.

use ratatui::style::Modifier;

use super::*;
use crate::{model::ListId, tui::gear::frame::HEADER_ROWS};

#[test]
fn the_maximal_layout_gives_both_boxes_a_fixed_title() {
    for selection in [
        Selection::List(ListId(2)),
        Selection::Lists,
        Selection::Closet,
    ] {
        let mut app = content_app(selection);
        let terminal = drawn(&mut app, 80, 26);
        let top = row_of(&terminal, 0);
        assert!(top.starts_with("╭─ Lists ─"), "{selection:?}: {top}");
        assert!(top.contains("╭─ Details ─"), "{selection:?}: {top}");
    }
}

#[test]
fn the_minimal_layout_has_a_line_between_the_panes() {
    let mut app = app();
    app.apply(Action::ToggleLayout);
    let terminal = drawn(&mut app, 80, 26);
    let text = screen(&terminal);
    assert!(!text.contains('╭'), "{}", shown(&terminal));
    let top = row_of(&terminal, 0);
    assert!(top.starts_with("\u{f02c8}  Closet "), "{top}");
    assert!(top.contains('│'), "{top}");
}

#[test]
fn the_pane_without_the_focus_is_dim() {
    let mut app = app();
    let terminal = drawn(&mut app, 80, 26);
    let (x, y) = find(&terminal, "Tarp");
    assert!(cell(&terminal, x, y).modifier.contains(Modifier::DIM));
    let (x, y) = find(&terminal, "Lists");
    assert!(!cell(&terminal, x, y).modifier.contains(Modifier::DIM));
}

#[test]
fn the_status_bar_shows_the_mode_the_counts_and_the_clock() {
    let mut app = app();
    let terminal = drawn(&mut app, 80, 26);
    let bar = row_of(&terminal, 24);
    for part in [" NORMAL ", "3 lists · 8 items", "Thu 19 Nov 15:04"] {
        assert!(bar.contains(part), "{part} in {bar}");
    }
    assert!(!bar.contains("glisr"), "the bar has no app name: {bar}");
    assert!(!bar.contains("chart"), "{bar}");
    assert!(!bar.contains("sort"), "{bar}");
}

#[test]
fn the_message_row_shows_the_hint_of_the_view() {
    let mut app = app();
    let terminal = drawn(&mut app, 80, 26);
    assert_eq!(row_of(&terminal, 25).trim(), "enter open · ? help");
    let mut app = content_app(Selection::List(ListId(1)));
    let terminal = drawn(&mut app, 80, 26);
    assert_eq!(
        row_of(&terminal, 25).trim(),
        "a add · e edit · + - qty · w C % u ! $ v flags · tab details · ? help"
    );
    assert!(!row_of(&terminal, 24).contains("chart"));
    // The measure of `t` belongs to the chart, so the details name it.
    app.list_view = ListView::Details;
    let details = "a add link · e edit · J K move · enter open";
    let terminal = drawn(&mut app, 80, 26);
    assert_eq!(
        row_of(&terminal, 25).trim(),
        format!("{details} · t: total · tab rows · ? help")
    );
    app.apply(Action::NextMeasure);
    let terminal = drawn(&mut app, 80, 26);
    assert_eq!(
        row_of(&terminal, 25).trim(),
        format!("{details} · t: base · tab rows · ? help")
    );
}

#[test]
fn the_hint_names_the_main_keys_of_each_pane() {
    for (selection, pane, hint) in [
        (Selection::Lists, Pane::Lists, "a add a list · ? help"),
        (
            Selection::List(ListId(1)),
            Pane::Lists,
            "R rename · e describe · s star · x remove · ? help",
        ),
        (
            Selection::Closet,
            Pane::Content,
            "a add · e edit · c category · M merge · x remove · ? help",
        ),
        (
            Selection::Lists,
            Pane::Content,
            "a add · R rename · e describe · s star · x remove · ? help",
        ),
    ] {
        let mut app = app_on(selection);
        app.pane = pane;
        let terminal = drawn(&mut app, 80, 26);
        assert_eq!(row_of(&terminal, 25).trim(), hint, "{selection:?} {pane:?}");
    }
}

#[test]
fn the_message_row_shows_a_notice_and_an_error_before_the_hint() {
    let mut app = app();
    app.status.text = "a notice".to_owned();
    let terminal = drawn(&mut app, 80, 26);
    assert_eq!(row_of(&terminal, 25).trim(), "a notice");
    app.status.error = Some("the store failed".to_owned());
    let terminal = drawn(&mut app, 80, 26);
    let (x, y) = find(&terminal, "the store failed");
    assert_eq!(y, 25);
    assert_eq!(cell(&terminal, x, y).fg, frame::alert_color());
}

#[test]
fn the_filter_shows_its_mode_and_its_text() {
    let mut app = app();
    app.apply(Action::Filter);
    app.filter_key(crossterm::event::KeyEvent::new(
        crossterm::event::KeyCode::Char('e'),
        crossterm::event::KeyModifiers::NONE,
    ));
    let terminal = drawn(&mut app, 80, 26);
    assert!(
        row_of(&terminal, 24).starts_with(" FILTER "),
        "{}",
        shown(&terminal)
    );
    assert!(row_of(&terminal, 25).contains("/e"), "{}", shown(&terminal));
}

#[test]
fn the_help_covers_the_panes_and_shows_its_mode() {
    let mut app = app();
    app.apply(Action::Help);
    let terminal = drawn(&mut app, 80, 26);
    assert!(
        screen(&terminal).contains("glisr keys"),
        "{}",
        shown(&terminal)
    );
    assert!(
        row_of(&terminal, 24).starts_with(" HELP "),
        "{}",
        shown(&terminal)
    );
}

#[test]
fn every_view_fits_every_size_and_layout() {
    for selection in [
        Selection::Closet,
        Selection::Lists,
        Selection::List(ListId(1)),
    ] {
        for layout in LAYOUTS {
            for (width, height) in SIZES.into_iter().chain([(20, 6), (1, 1)]) {
                let mut app = content_app(selection);
                app.panes = frame::Panes::new(layout, true);
                drawn(&mut app, width, height);
                assert_eq!(app.mouse.layout.screen.width, width);
            }
        }
    }
}

#[test]
fn the_bar_shows_the_item_of_the_buffer_as_a_pill() {
    let mut app = app();
    let terminal = drawn(&mut app, 80, 26);
    assert!(
        !row_of(&terminal, 24).contains(" Stove "),
        "{}",
        shown(&terminal)
    );
    app.buffer = Some(crate::tui::gear::app::Buffer {
        item: crate::model::ItemId(4),
        qty: 1,
        flags: crate::model::Flags::default(),
    });
    let terminal = drawn(&mut app, 80, 26);
    assert!(
        row_of(&terminal, 24).contains(" Stove "),
        "{}",
        shown(&terminal)
    );
    let pill = (0..80).find(|x| cell(&terminal, *x, 24).symbol() == "S");
    let x = pill.unwrap();
    assert_eq!(cell(&terminal, x, 24).bg, frame::pill().bg.unwrap());
}

#[test]
fn the_right_pane_has_padding_in_both_layouts() {
    for layout in LAYOUTS {
        let mut app = content_app(Selection::Closet);
        app.panes = frame::Panes::new(layout, true);
        let terminal = drawn(&mut app, 80, 26);
        let content = app.mouse.layout.content;
        let blank = |x: u16, y: u16| cell(&terminal, x, y).symbol() == " ";
        // The rule under the header crosses the whole pane, as the rules of a list do.
        let rule_row = content.y + HEADER_ROWS;
        let side = |x: u16, y: u16| blank(x, y) || y == rule_row;
        // The header takes the top row of the bare pane, as in the Weather tab.
        assert_eq!(
            content_row(&terminal, &app, content.y).trim(),
            "Closet",
            "{layout:?}: the header starts on the top row{}",
            shown(&terminal)
        );
        for x in content.x..content.right() {
            assert!(
                blank(x, content.bottom() - 1),
                "{layout:?}: the bottom row{}",
                shown(&terminal)
            );
        }
        for y in content.y..content.bottom() {
            assert!(
                side(content.x, y),
                "{layout:?}: the left side{}",
                shown(&terminal)
            );
            assert!(
                side(content.right() - 1, y),
                "{layout:?}: the right side{}",
                shown(&terminal)
            );
        }
        let below = content.y + HEADER_ROWS + 1;
        assert_eq!(
            find(&terminal, "Shelter"),
            (content.x + 1, below),
            "{layout:?}: the heading starts after the padding and the header"
        );
        let (_, first) = app.mouse.layout.lines[0];
        assert_eq!((first.x, first.y), (content.x + 1, below));
        assert_eq!(first.width, content.width - 2);
        assert_eq!(
            app.content_rows,
            usize::from(content.height - 1 - HEADER_ROWS - 1)
        );
    }
}

#[test]
fn the_bar_shows_the_selected_list_with_its_kind() {
    let mut app = content_app(Selection::List(ListId(2)));
    let terminal = drawn(&mut app, 140, 26);
    let bar = row_of(&terminal, 24);
    assert!(bar.contains("gear: Elbe by bike"), "{bar}");
    app.pane = Pane::Lists;
    let terminal = drawn(&mut app, 140, 26);
    assert!(row_of(&terminal, 24).contains("gear: Elbe by bike"));
    // In the lists table, the bar names the list under the cursor of the right pane.
    let mut app = content_app(Selection::Lists);
    let terminal = drawn(&mut app, 140, 26);
    let first = app.selected_list().map(|list| list.name.clone());
    assert_eq!(first, None);
    let bar = row_of(&terminal, 24);
    assert!(bar.contains(": Bavarian Forest"), "{bar}");
    let mut app = content_app(Selection::Closet);
    let terminal = drawn(&mut app, 140, 26);
    assert!(
        !row_of(&terminal, 24).contains(": "),
        "{}",
        shown(&terminal)
    );
}

fn linked(list: ListId) -> Vec<crate::tui::links::LinkedAdventure> {
    vec![crate::tui::links::LinkedAdventure {
        id: crate::model::AdventureId(1),
        name: "Ridge Trail".to_owned(),
        status: crate::model::Status::Done,
        list,
    }]
}

#[test]
fn the_hint_names_g_r_after_help_for_a_list_with_an_adventure() {
    let mut app = app_on(Selection::List(ListId(1)));
    app.pane = Pane::Lists;
    let terminal = drawn(&mut app, 80, 26);
    assert!(!row_of(&terminal, 25).contains("g r"));
    app.adventures = linked(ListId(1));
    let terminal = drawn(&mut app, 80, 26);
    assert_eq!(
        row_of(&terminal, 25).trim(),
        "R rename · e describe · s star · x remove · ? help · g r adventure"
    );
}

#[test]
fn the_hint_names_g_r_for_the_row_of_the_lists_table() {
    let mut app = content_app(Selection::Lists);
    app.adventures = linked(ListId(1));
    let terminal = drawn(&mut app, 120, 26);
    let row = row_of(&terminal, 25);
    assert!(row.contains("? help · g r adventure"), "{row}");
}

#[test]
fn a_narrow_row_drops_g_r_and_keeps_help() {
    let mut app = content_app(Selection::List(ListId(1)));
    app.adventures = linked(ListId(1));
    let terminal = drawn(&mut app, 80, 26);
    let row = row_of(&terminal, 25);
    assert!(row.trim().ends_with("? help"), "{row}");
}
