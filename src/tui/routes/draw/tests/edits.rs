//! The message row of the edits: the hints, a prompt, the draft of the notes and a question, and
//! the cursor of the details.

use super::*;

fn last_row(terminal: &Terminal<TestBackend>) -> String {
    rows(terminal).pop().unwrap()
}

#[test]
fn the_message_row_shows_the_hint_of_the_pane_and_of_the_line() {
    let mut app = on_ridge();
    let terminal = drawn(&mut app, 160, 34);
    let hint = last_row(&terminal);
    assert!(
        hint.contains("a add · R rename · d dates · e notes · D planned · i import · x remove"),
        "{hint}"
    );
    assert!(
        hint.contains(
            "ob brouter-web · oa outdooractive · p packing list · g t search transport · ? help"
        ),
        "{hint}"
    );
    app.trips = vec![crate::tui::transport::app::tests::ridge_trip(
        crate::model::Direction::Return,
    )];
    let hint = last_row(&drawn(&mut app, 160, 34));
    assert!(hint.contains("g t search transport · ? help"), "{hint}");
    app.trips
        .push(crate::tui::transport::app::tests::ridge_trip(
            crate::model::Direction::Outbound,
        ));
    let hint = last_row(&drawn(&mut app, 160, 34));
    assert!(
        hint.contains("p packing list · g t transport · ? help"),
        "{hint}"
    );
    app.apply(Action::Enter);
    let hint = last_row(&drawn(&mut app, 160, 34));
    assert!(
        hint.contains("r fetch the areas again · ga areas on the map"),
        "{hint}"
    );
    app.apply(Action::Down);
    let hint = last_row(&drawn(&mut app, 160, 34));
    assert!(
        hint.contains("e edit · d dates · D planned · i import"),
        "{hint}"
    );
    app.apply(Action::Last);
    let hint = last_row(&drawn(&mut app, 160, 34));
    assert!(
        hint.contains("a add link · e edit · x remove · J K move · enter open"),
        "{hint}"
    );
    // A planned adventure offers `D done`.
    app.focus_adventures();
    app.select(0);
    let hint = last_row(&drawn(&mut app, 160, 34));
    assert!(hint.contains("D done"), "{hint}");
    let mut empty = App::new(Vec::new(), frame::Layout::Maximal);
    let hint = last_row(&drawn(&mut empty, 160, 34));
    assert!(
        hint.contains("a add an adventure · / filter · ? help"),
        "{hint}"
    );
}

#[test]
fn p_and_g_p_join_the_hint_while_the_row_has_room() {
    let mut app = on_ridge();
    app.lists = vec![crate::tui::links::PackingList {
        id: crate::model::ListId(1),
        name: "Summer Hike".to_owned(),
        base: crate::model::Grams::new(4200),
        template: true,
    }];
    let index = app.order[app.cursor];
    app.adventures[index].list_id = Some(crate::model::ListId(1));
    let hint = last_row(&drawn(&mut app, 140, 34));
    assert!(
        hint.contains("oa outdooractive · p packing list · ? help"),
        "{hint}"
    );
    // `g p` needs 11 more cells than the row of 140 has.
    let hint = last_row(&drawn(&mut app, 160, 34));
    assert!(
        hint.contains("oa outdooractive · p packing list · g p gear · ? help"),
        "{hint}"
    );
    // A narrow row drops both and keeps `? help`.
    let hint = last_row(&drawn(&mut app, 120, 34));
    assert!(hint.contains("oa outdooractive · ? help"), "{hint}");
    // The heading of the notes has a shorter hint, so both fit.
    app.apply(Action::Enter);
    app.apply(Action::Down);
    let hint = last_row(&drawn(&mut app, 120, 34));
    assert!(
        hint.contains("oa outdooractive · p packing list · g p gear · ? help"),
        "{hint}"
    );
}

#[test]
fn the_cursor_of_the_details_shows_on_its_line_only_with_the_focus() {
    let mut app = on_ridge();
    app.apply(Action::Enter);
    app.apply(Action::Last);
    let terminal = drawn(&mut app, 100, 34);
    let buffer = terminal.backend().buffer();
    let rows = rows(&terminal);
    let y = rows
        .iter()
        .position(|row| row.contains("Tour  https://example.org/tour"))
        .unwrap();
    let byte = rows[y].find("Tour  https").unwrap();
    let x = rows[y]
        .char_indices()
        .take_while(|(index, _)| *index < byte)
        .count();
    let at = (u16::try_from(x).unwrap(), u16::try_from(y).unwrap());
    let selected = frame::selection().bg;
    let cell = |buffer: &Buffer| buffer[at].bg;
    assert_eq!(Some(cell(buffer)), selected);
    app.focus_adventures();
    let terminal = drawn(&mut app, 100, 34);
    assert_ne!(Some(cell(terminal.backend().buffer())), selected);
}

#[test]
fn a_prompt_shows_its_label_its_text_and_its_keys() {
    let mut app = on_ridge();
    app.apply(Action::Rename);
    let terminal = drawn(&mut app, 140, 30);
    let row = last_row(&terminal);
    assert!(row.contains("rename: Ridge Trail"), "{row}");
    assert!(row.contains("enter save · ^g editor · esc cancel"), "{row}");
    assert!(screen(&terminal).contains("EDIT"));
}

#[test]
fn the_draft_of_the_notes_grows_and_the_bar_shows_its_keys() {
    let mut app = on_ridge();
    app.apply(Action::Edit);
    app.take_editor_text("Day 1\nDay 2\nDay 3".to_owned());
    let terminal = drawn(&mut app, 140, 30);
    let rows = rows(&terminal);
    let tail = rows[rows.len() - 3..].join("\n");
    assert!(tail.contains("❯ Day 1"), "{tail}");
    assert!(tail.contains("Day 3"), "{tail}");
    let bar = &rows[rows.len() - 4];
    assert!(bar.contains("enter save · ⌥enter newline"), "{bar}");
}

#[test]
fn a_question_shows_its_text_and_the_mode() {
    let mut app = on_ridge();
    app.apply(Action::Remove);
    let terminal = drawn(&mut app, 140, 30);
    let row = last_row(&terminal);
    assert!(
        row.contains("remove the adventure \"Ridge Trail\" with its tracks"),
        "{row}"
    );
    assert!(screen(&terminal).contains("CONFIRM"));
}

#[test]
fn the_kind_question_of_the_import_and_the_running_import_show() {
    let mut app = on_ridge();
    app.apply(Action::Import);
    let terminal = drawn(&mut app, 140, 30);
    let row = last_row(&terminal);
    assert!(row.contains("import a GPX file as"), "{row}");
    assert!(row.contains("planned"), "{row}");
    assert!(row.contains("tracked"), "{row}");
    assert!(!screen(&terminal).contains("importing…"));
    app.overlay = None;
    app.import_started(std::path::Path::new("day.gpx"));
    let terminal = drawn(&mut app, 140, 30);
    let bar = rows(&terminal).into_iter().rev().nth(1).unwrap();
    assert!(bar.contains("importing…"), "{bar}");
}

#[test]
fn the_notes_drop_the_empty_lines_at_their_end() {
    let mut app = on_ridge();
    let id = app.selected().unwrap().id;
    for adventure in &mut app.adventures {
        if adventure.id == id {
            "Day 1\n\n".clone_into(&mut adventure.notes);
        }
    }
    let rows = rows(&drawn(&mut app, 120, 100));
    let day = rows
        .iter()
        .position(|row| row.contains("│ Day 1"))
        .unwrap_or_else(|| panic!("{}", rows.join("\n")));
    // One empty line, then the next heading.
    assert!(
        !rows[day + 1].contains("Post-trip notes"),
        "{}",
        rows[day + 1]
    );
    assert!(
        rows[day + 2].contains("Post-trip notes"),
        "{}",
        rows.join("\n")
    );
}
