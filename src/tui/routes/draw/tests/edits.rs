//! The message row of the edits: the hints, a prompt, the draft of the notes and a question, and
//! the inner cursor of the links.

use super::*;

fn last_row(terminal: &Terminal<TestBackend>) -> String {
    rows(terminal).pop().unwrap()
}

#[test]
fn the_message_row_shows_the_hint_of_the_pane_and_of_the_box() {
    let mut app = on_ridge();
    let terminal = drawn(&mut app, 160, 34);
    let hint = last_row(&terminal);
    assert!(
        hint.contains("a add · R rename · d dates · e notes · D planned · x remove"),
        "{hint}"
    );
    assert!(!hint.contains("import"), "{hint}");
    assert!(
        hint.contains("ob brouter-web · oa outdooractive · g t search transport · ? help"),
        "{hint}"
    );
    app.transports = vec![crate::tui::transport::app::tests::ridge_transport(false)];
    let hint = last_row(&drawn(&mut app, 160, 34));
    assert!(hint.contains("g t search transport · ? help"), "{hint}");
    app.transports = vec![crate::tui::transport::app::tests::ridge_transport(true)];
    let hint = last_row(&drawn(&mut app, 160, 34));
    assert!(
        hint.contains("oa outdooractive · g t transport · ? help"),
        "{hint}"
    );
    app.apply(Action::Enter);
    let hint = last_row(&drawn(&mut app, 160, 34));
    assert!(
        hint.contains("h j k l boxes · i enter · = - zoom · 0 fit · d dates · D planned"),
        "{hint}"
    );
    for (target, enter) in [
        (DetailBox::Elevation, "h j k l boxes · d dates"),
        (DetailBox::Transport, "h j k l boxes · i transport"),
        (DetailBox::Forecast, "h j k l boxes · i weather"),
        (DetailBox::PackingList, "h j k l boxes · i packing list"),
        (DetailBox::Notes, "h j k l boxes · i e edit"),
    ] {
        app.focus(target);
        let hint = last_row(&drawn(&mut app, 160, 34));
        assert!(hint.contains(enter), "{target:?}: {hint}");
    }
    for (target, inside) in [
        (
            DetailBox::Map,
            "h j k l pan · = - zoom · 0 fit · m layer · a areas · esc leave",
        ),
        (
            DetailBox::Areas,
            "r fetch the areas again · za areas on the map",
        ),
        (
            DetailBox::Pois(crate::model::PoiGroup::Water),
            "j k move · enter show on the map · oo osm · og google maps",
        ),
        (
            DetailBox::Links,
            "a add link · e edit · x remove · J K move · enter open",
        ),
    ] {
        app.focus(target);
        app.apply(Action::EnterBox);
        let hint = last_row(&drawn(&mut app, 160, 34));
        assert!(hint.contains(inside), "{target:?}: {hint}");
        assert!(screen(&drawn(&mut app, 160, 34)).contains(" BOX "));
        app.apply(Action::Back);
    }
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
fn g_p_joins_the_hint_while_the_row_has_room() {
    let mut app = on_ridge();
    app.lists = vec![crate::tui::links::PackingList {
        id: crate::model::ListId(1),
        name: "Summer Hike".to_owned(),
        base: crate::model::Grams::new(4200),
        template: true,
    }];
    let index = app.order[app.cursor];
    app.adventures[index].list_id = Some(crate::model::ListId(1));
    // A narrow row drops `g p` and keeps `? help`.
    let hint = last_row(&drawn(&mut app, 110, 34));
    assert!(hint.contains("oa outdooractive · ? help"), "{hint}");
    let hint = last_row(&drawn(&mut app, 130, 34));
    assert!(
        hint.contains("oa outdooractive · g p gear · ? help"),
        "{hint}"
    );
    // The box of the notes has a shorter hint, so `g p` fits.
    app.apply(Action::Enter);
    app.focus(DetailBox::Notes);
    let hint = last_row(&drawn(&mut app, 114, 34));
    assert!(
        hint.contains("oa outdooractive · g p gear · ? help"),
        "{hint}"
    );
}

#[test]
fn the_inner_cursor_shows_on_its_line_only_inside_the_box() {
    let mut app = on_ridge();
    app.apply(Action::Enter);
    app.focus(DetailBox::Links);
    app.apply(Action::EnterBox);
    let terminal = drawn(&mut app, 100, 34);
    let buffer = terminal.backend().buffer();
    let rows = rows(&terminal);
    let y = rows
        .iter()
        .position(|row| row.contains("https://example.org/tour"))
        .unwrap_or_else(|| panic!("{rows:#?}"));
    let byte = rows[y].find("https").unwrap();
    let x = rows[y]
        .char_indices()
        .take_while(|(index, _)| *index < byte)
        .count();
    let at = (u16::try_from(x).unwrap(), u16::try_from(y).unwrap());
    let selected = frame::selection().bg;
    let cell = |buffer: &Buffer| buffer[at].bg;
    assert_eq!(Some(cell(buffer)), selected);
    app.apply(Action::Back);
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
fn the_error_of_a_prompt_that_stays_open_takes_the_place_of_the_label() {
    let mut app = on_ridge();
    app.apply(Action::Dates);
    app.take_editor_text("someday".to_owned());
    let enter = crossterm::event::KeyEvent::from(crossterm::event::KeyCode::Enter);
    assert_eq!(app.dialog_key(&enter), None);
    let row = last_row(&drawn(&mut app, 140, 30));
    assert!(row.contains("\"someday\" is no date"), "{row}");
    assert!(!row.contains("dates ("), "{row}");
    assert!(matches!(app.overlay, Some(Overlay::Prompt(_))));
    // The draft of the notes shows the error in place of its prompt.
    app.status.error = None;
    app.overlay = None;
    app.apply(Action::Edit);
    app.status.error = Some("the notes changed outside this editor".to_owned());
    let row = last_row(&drawn(&mut app, 140, 30));
    assert!(
        row.contains("the notes changed outside this editor: "),
        "{row}"
    );
    assert!(!row.contains('❯'), "{row}");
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
        row.contains(
            "remove \"Ridge Trail\" with its tracks, or one track  y adventure  p planned"
        ),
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
    app.apply(Action::Enter);
    app.focus(DetailBox::PostNotes);
    let rows = rows(&drawn(&mut app, 120, 100));
    let day = rows
        .iter()
        .position(|row| row.contains("│ Day 1"))
        .unwrap_or_else(|| panic!("{}", rows.join("\n")));
    // The bottom border of the notes, then the box of the post-trip notes.
    assert!(rows[day + 1].contains("╰─"), "{}", rows[day + 1]);
    assert!(
        rows[day + 2].contains("─ Post-trip notes "),
        "{}",
        rows.join("\n")
    );
}
