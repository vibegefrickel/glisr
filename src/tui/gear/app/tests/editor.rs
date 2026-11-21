//! The text of Ctrl-G: which field gives its text to the editor, and where the result goes.

use super::*;
use crate::{model::ClosetPlace, tui::gear::app::picker::PickerKind};

/// The app with the item form of the tarp open on `field`.
fn form_on(field: FormField) -> App {
    let mut app = app();
    app.open_item_form(ItemId(1));
    if let Some(Overlay::Form(form)) = &mut app.overlay {
        form.field = field;
    }
    app
}

#[test]
fn no_text_field_without_a_dialog_in_the_help_and_in_a_question() {
    let mut app = app();
    assert_eq!(app.editor_text(), None);
    app.overlay = Some(Overlay::Help);
    assert_eq!(app.editor_text(), None);
    app.take_editor_text("ignored".to_owned());
    assert_eq!(app.overlay, Some(Overlay::Help));
}

#[test]
fn the_filter_of_the_left_pane_takes_the_text_and_selects_the_first_match() {
    let mut app = app();
    app.overlay = Some(Overlay::Filter);
    assert_eq!(app.editor_text(), Some((String::new(), false)));
    app.take_editor_text("elbe".to_owned());
    assert_eq!(app.entry_filter.text(), "elbe");
    assert_eq!(app.selection(), Selection::List(ListId(2)));
    // The same text again changes nothing.
    app.entry_cursor = 0;
    app.take_editor_text("elbe".to_owned());
    assert_eq!(app.entry_cursor, 0);
}

#[test]
fn the_form_gives_the_field_with_the_focus_and_the_category_field_has_no_text() {
    let mut app = form_on(FormField::Name);
    assert_eq!(app.editor_text(), Some(("Tarp".to_owned(), false)));
    app.take_editor_text("Flat tarp".to_owned());
    let Some(Overlay::Form(form)) = &app.overlay else {
        panic!("no form");
    };
    assert_eq!(form.name.text(), "Flat tarp");
    let mut app = form_on(FormField::Description);
    app.take_editor_text("Silnylon".to_owned());
    let Some(Overlay::Form(form)) = &app.overlay else {
        panic!("no form");
    };
    assert_eq!(form.description.text(), "Silnylon");
    let app = form_on(FormField::ClosetCategory);
    assert_eq!(app.editor_text(), None);
}

#[test]
fn the_picker_of_the_form_gives_its_filter() {
    let mut app = form_on(FormField::ClosetCategory);
    if let Some(Overlay::Form(form)) = &mut app.overlay {
        form.closet_category = ClosetPlace::Existing(ClosetCategoryId(1));
        let mut picker = Picker::new(PickerKind::FormCategory);
        picker.cursor = 2;
        form.picker = Some(picker);
    }
    assert_eq!(app.editor_text(), Some((String::new(), false)));
    app.take_editor_text("kit".to_owned());
    let Some(Overlay::Form(form)) = &app.overlay else {
        panic!("no form");
    };
    let picker = form.picker.as_ref().unwrap();
    assert_eq!((picker.filter.text(), picker.cursor), ("kit", 0));
}
