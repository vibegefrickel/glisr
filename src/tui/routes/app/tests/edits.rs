//! The dialogs and the editor fields of the edits, without the store.

use super::*;
use crate::tui::routes::app::dialog::PromptKind;

#[test]
fn each_prompt_has_its_label_and_only_the_notes_have_line_breaks() {
    let id = AdventureId(1);
    let link = LinkId(1);
    for (kind, label) in [
        (PromptKind::NewAdventure, "new adventure: "),
        (PromptKind::Rename(id), "rename: "),
        (PromptKind::Notes(id, NoteKind::Before), "notes: "),
        (PromptKind::Notes(id, NoteKind::After), "post-trip notes: "),
        (PromptKind::NewLink(id), "link (label url): "),
        (PromptKind::EditLink(id, link), "link (label url): "),
        (PromptKind::Outdooractive(id), "outdooractive url: "),
        (
            PromptKind::Brouter,
            "brouter-web at (latitude, longitude): ",
        ),
        (
            PromptKind::Import(id, TrackKind::Planned),
            "planned gpx file: ",
        ),
    ] {
        assert_eq!(kind.label(), label);
        assert_eq!(kind.multi_line(), matches!(kind, PromptKind::Notes(..)));
    }
    assert!(
        PromptKind::Dates(id)
            .label()
            .starts_with("dates (18.5.2026")
    );
}

#[test]
fn every_edit_names_its_adventure_except_a_new_one() {
    let id = AdventureId(3);
    assert_eq!(Edit::AddAdventure("Coast".to_owned()).adventure(), None);
    assert_eq!(Edit::RemoveLink(id, LinkId(1)).adventure(), Some(id));
    assert_eq!(Edit::Status(id, Status::Done).adventure(), Some(id));
}

#[test]
fn the_editor_takes_the_filter_of_the_picker_and_no_field_of_the_help_or_a_question() {
    let mut app = app();
    app.lists = vec![PackingList {
        id: ListId(1),
        name: "Summer Hike".to_owned(),
        base: crate::model::Grams::new(4200),
    }];
    app.apply(Action::PackingList);
    assert_eq!(app.editor_text(), Some((String::new(), false)));
    app.take_editor_text("summer".to_owned());
    assert_eq!(app.editor_text(), Some(("summer".to_owned(), false)));
    assert_eq!(app.list_picker().unwrap().cursor, 0);
    app.overlay = Some(Overlay::Help);
    assert_eq!(app.editor_text(), None);
    app.take_editor_text("nothing".to_owned());
    assert_eq!(app.overlay, Some(Overlay::Help));
    app.overlay = None;
    app.apply(Action::Remove);
    assert_eq!(app.mode(), Mode::Confirm);
    assert_eq!(app.editor_text(), None);
    // A dialog key without a dialog changes nothing.
    app.overlay = Some(Overlay::Help);
    let key = KeyEvent::from(KeyCode::Char('y'));
    assert_eq!(app.dialog_key(&key), None);
    assert_eq!(app.overlay, Some(Overlay::Help));
}

#[test]
fn a_new_filter_from_the_editor_moves_the_cursor_to_the_first_match() {
    let mut app = app();
    app.select(3);
    app.apply(Action::Filter);
    app.take_editor_text("ridge".to_owned());
    assert_eq!(app.selected().unwrap().name, "Ridge Trail");
    assert_eq!(app.editor_text(), Some(("ridge".to_owned(), false)));
}
