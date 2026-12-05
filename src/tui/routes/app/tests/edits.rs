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
            PromptKind::ChangeOutdooractive(id),
            "outdooractive url (empty removes): ",
        ),
        (
            PromptKind::Brouter,
            "brouter-web at (place or latitude, longitude): ",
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
    assert_eq!(
        Edit::Activity(id, crate::model::Activity::Bike).adventure(),
        Some(id)
    );
    assert_eq!(Edit::Group(id, true).adventure(), Some(id));
}

#[test]
fn the_editor_takes_the_filter_of_the_picker_and_no_field_of_the_help_or_a_question() {
    let mut app = app();
    app.lists = vec![PackingList {
        id: ListId(1),
        name: "Summer Hike".to_owned(),
        base: crate::model::Grams::new(4200),
        template: true,
    }];
    pick_list(&mut app);
    assert_eq!(app.editor_text(), Some((String::new(), false)));
    app.take_editor_text("summer".to_owned());
    assert_eq!(app.editor_text(), Some(("summer".to_owned(), false)));
    assert_eq!(app.list_picker().unwrap().cursor, 0);
    app.overlay = Some(Overlay::Help);
    assert_eq!(app.editor_text(), None);
    app.take_editor_text("nothing".to_owned());
    assert_eq!(app.overlay, Some(Overlay::Help));
    app.overlay = None;
    app.focus_adventures();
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

#[test]
fn the_editor_takes_the_filter_of_the_picker_of_the_places() {
    let mut app = app();
    let hit = crate::geo::search::Hit {
        name: "Leipzig".to_owned(),
        region: Some("Saxony".to_owned()),
        country: Some("Germany".to_owned()),
        country_code: Some("DE".to_owned()),
        latitude: 51.34,
        longitude: 12.37,
        timezone: None,
    };
    app.search_place("Leipzig".to_owned());
    assert!(app.places_found("Leipzig", Ok(vec![hit])));
    assert_eq!(app.mode(), Mode::Pick);
    assert!(app.picking());
    assert_eq!(app.editor_text(), Some((String::new(), false)));
    app.take_editor_text("saxony".to_owned());
    let picker = app.place_picker().unwrap();
    assert_eq!(picker.filter.text(), "saxony");
    assert_eq!(App::place_choices(picker).len(), 1);
    // An unknown filter leaves no choice, so Enter opens nothing and closes the picker.
    app.take_editor_text("halle".to_owned());
    assert_eq!(app.picker_key(&KeyEvent::from(KeyCode::Enter)), None);
    assert_eq!(app.overlay, None);
    assert_eq!(app.place_picker_key(&KeyEvent::from(KeyCode::Enter)), None);
}

#[test]
fn a_removed_track_with_pois_keeps_the_focused_box() {
    let mut app = import::on_ridge_notes();
    let mut adventures = adventures();
    adventures[0]
        .tracks
        .retain(|track| track.kind != TrackKind::Tracked);
    app.edited(
        adventures,
        &Edit::RemoveTrack(AdventureId(1), TrackKind::Tracked),
        None,
    );
    assert_eq!(app.selected().unwrap().id, AdventureId(1));
    assert_eq!(app.focused_box(), Some(DetailBox::Notes));
    assert_eq!(
        app.poi_cursor, 0,
        "the cursor keeps its index within no POIs"
    );
}

#[test]
fn an_edit_that_moves_another_adventure_onto_the_row_of_the_cursor_resets_the_details() {
    let mut app = import::on_ridge_notes();
    app.detail_scroll = 4;
    let mut adventures = app.adventures.clone();
    let days = (date(2026, 7, 1), date(2026, 7, 2));
    adventures[3].start_date = Some(days.0);
    adventures[3].end_date = Some(days.1);
    app.edited(adventures, &Edit::Dates(AdventureId(4), Some(days)), None);
    assert_eq!(app.selected().unwrap().id, AdventureId(4));
    assert_eq!(app.cursor, 2);
    assert_eq!((app.detail_box, app.detail_scroll), (DetailBox::Map, 0));
}

#[test]
fn a_key_without_an_edit_keeps_the_prompt_and_its_text() {
    let mut app = app();
    app.apply(Action::Rename);
    let before = app.editor_text();
    assert!(before.is_some());
    assert_eq!(app.dialog_key(&KeyEvent::from(KeyCode::F(5))), None);
    assert_eq!(app.editor_text(), before);
    assert!(matches!(app.overlay, Some(Overlay::Prompt(_))));
}

#[test]
fn the_same_filter_from_the_editor_keeps_the_cursor() {
    let mut app = app();
    app.apply(Action::Filter);
    app.take_editor_text("a".to_owned());
    let first = app.cursor;
    app.overlay = None;
    app.apply(Action::Down);
    let second = app.cursor;
    assert_ne!(first, second);
    app.apply(Action::Filter);
    app.take_editor_text("a".to_owned());
    assert_eq!(app.cursor, second);
}

#[test]
fn an_edit_that_the_filter_hides_clears_the_filter_and_keeps_the_cursor_on_it() {
    let mut app = app();
    app.set_filter("ridge");
    let id = app.selected().unwrap().id;
    let mut adventures = adventures();
    for adventure in &mut adventures {
        if adventure.id == id {
            "Coast Path".clone_into(&mut adventure.name);
        }
    }
    app.edited(adventures, &Edit::Rename(id, "Coast Path".to_owned()), None);
    assert_eq!(app.filter.text(), "");
    assert_eq!(app.selected().unwrap().name, "Coast Path");
}
