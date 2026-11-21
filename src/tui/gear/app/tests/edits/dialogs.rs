//! The keys of the dialogs: the picker, the prompt and the question, and the mouse while a dialog
//! is open.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::Rect;

use super::{Fixture, item_named};
use crate::tui::gear::app::{
    ContentLine, Mode, Overlay, Picker, Selection,
    picker::{Pick, PickerKind},
};

/// The fixture with `Bavarian Forest` open, the cursor on its first heading and the item
/// picker open.
fn item_picker() -> Fixture {
    let mut fixture = Fixture::new();
    fixture.open_list("Bavarian Forest");
    fixture.press(KeyCode::Char('a'));
    fixture
}

/// The open picker.
fn picker(fixture: &Fixture) -> &Picker {
    match &fixture.app().overlay {
        Some(Overlay::Picker(picker)) => picker,
        Some(Overlay::Form(form)) => form.picker.as_ref().unwrap(),
        _ => panic!("no picker"),
    }
}

#[test]
fn arrows_and_ctrl_keys_move_the_picker_and_stop_at_the_ends() {
    let mut fixture = item_picker();
    fixture.press(KeyCode::Down);
    fixture.press(KeyCode::Down);
    assert_eq!(picker(&fixture).cursor, 2);
    fixture.control('j');
    fixture.control('n');
    assert_eq!(picker(&fixture).cursor, 4);
    fixture.press(KeyCode::Up);
    fixture.control('k');
    fixture.control('p');
    assert_eq!(picker(&fixture).cursor, 1);
    for _ in 0..3 {
        fixture.press(KeyCode::Up);
    }
    assert_eq!(picker(&fixture).cursor, 0);
    for _ in 0..20 {
        fixture.press(KeyCode::Down);
    }
    assert_eq!(picker(&fixture).cursor, 7, "the closet has 8 items");
}

#[test]
fn every_letter_filters_and_the_cursor_goes_back_to_the_first_choice() {
    let mut fixture = item_picker();
    fixture.press(KeyCode::Down);
    fixture.keys("ja");
    assert_eq!(picker(&fixture).filter.text(), "ja");
    assert_eq!(picker(&fixture).cursor, 0);
    let labels: Vec<String> = fixture
        .app()
        .picker_choices(picker(&fixture))
        .into_iter()
        .map(|choice| choice.label)
        .collect();
    assert_eq!(labels, ["Rain jacket", "New item \"ja\""]);
    fixture.press(KeyCode::Backspace);
    fixture.press(KeyCode::Backspace);
    assert_eq!(fixture.app().picker_choices(picker(&fixture)).len(), 8);
}

#[test]
fn the_filter_matches_the_description_too() {
    let mut fixture = item_picker();
    fixture.keys("merino");
    let choices = fixture.app().picker_choices(picker(&fixture));
    let socks = item_named(&fixture.app().library, "Wool socks").id;
    assert_eq!(choices[0].pick, Pick::Item(socks));
    assert_eq!(choices[0].detail, "60 g");
}

#[test]
fn esc_closes_the_picker_without_a_write() {
    let mut fixture = item_picker();
    let before = fixture.stored();
    fixture.press(KeyCode::Esc);
    assert!(fixture.closed());
    assert_eq!(fixture.stored(), before);
}

#[test]
fn enter_without_a_choice_closes_the_picker() {
    let mut fixture = Fixture::new();
    fixture.open(Selection::Closet);
    let tarp = fixture.item("Tarp").id;
    fixture.cursor_on(ContentLine::Item(tarp));
    fixture.press(KeyCode::Char('M'));
    fixture.keys("nothing");
    assert!(fixture.app().picker_choices(picker(&fixture)).is_empty());
    fixture.press(KeyCode::Enter);
    assert!(fixture.closed());
    assert_eq!(fixture.stored().items.len(), 8);
}

#[test]
fn the_picker_scrolls_so_that_the_cursor_stays_in_its_rows() {
    let mut picker = Picker::new(PickerKind::FormCategory);
    assert_eq!(picker.scroll(10), 0);
    picker.cursor = 9;
    assert_eq!(picker.scroll(10), 0);
    assert_eq!(picker.scroll(4), 6, "a short pane shows 4 choices");
    picker.cursor = 12;
    assert_eq!(picker.scroll(10), 3);
    assert_eq!(picker.scroll(0), 12);
}

#[test]
fn the_new_item_choice_opens_the_form_and_the_form_adds_the_item_and_its_row() {
    let mut fixture = item_picker();
    fixture.keys("Bivy bag");
    fixture.press(KeyCode::Up);
    assert_eq!(
        picker(&fixture).cursor,
        0,
        "the only choice is the new item"
    );
    fixture.press(KeyCode::Enter);
    let Some(Overlay::Form(form)) = &fixture.app().overlay else {
        panic!("no form");
    };
    assert_eq!(form.name.text(), "Bivy bag");
    assert_eq!(form.title(), "New item");
    fixture.keys("\t\t180");
    fixture.control('s');
    let shelter = fixture.category("Bavarian Forest", "Shelter");
    let bivy = item_named(&fixture.app().library, "Bivy bag");
    let row = shelter.rows.last().unwrap();
    assert_eq!(row.item, bivy.id);
    assert_eq!(
        bivy.closet_category,
        fixture.closet_category("Shelter").id,
        "the closet category takes the name of the category of the cursor"
    );
    assert_eq!(fixture.line(), Some(ContentLine::Row(shelter.id, row.id)));
    assert_eq!(fixture.stored(), fixture.app().library);
}

#[test]
fn a_list_category_without_a_closet_category_gives_the_new_item_miscellaneous() {
    let mut fixture = Fixture::new();
    fixture.open_list("Bavarian Forest");
    fixture.keys("ALeft pannier\n");
    let pannier = fixture.category("Bavarian Forest", "Left pannier").id;
    assert_eq!(fixture.line(), Some(ContentLine::Category(pannier)));
    fixture.keys("aBivy bag\n\t\t180");
    fixture.control('s');
    let bivy = item_named(&fixture.app().library, "Bivy bag");
    assert_eq!(
        bivy.closet_category,
        fixture.closet_category("Miscellaneous").id,
        "a list category names a place, so it never becomes a closet category"
    );
    let names: Vec<_> = fixture
        .app()
        .library
        .closet_categories
        .iter()
        .map(|category| category.name.as_str())
        .collect();
    assert!(!names.contains(&"Left pannier"), "{names:?}");
    assert_eq!(fixture.stored(), fixture.app().library);
}

#[test]
fn a_prompt_edits_its_text_and_esc_closes_it_without_a_write() {
    let mut fixture = Fixture::new();
    fixture.open(Selection::Lists);
    fixture.keys("aCoastx");
    fixture.press(KeyCode::Backspace);
    let Some(Overlay::Prompt(prompt)) = &fixture.app().overlay else {
        panic!("no prompt");
    };
    assert_eq!(prompt.field.text(), "Coast");
    fixture.press(KeyCode::Up);
    fixture.press(KeyCode::Esc);
    assert!(fixture.closed());
    assert_eq!(fixture.stored().lists.len(), 3);
}

#[test]
fn a_control_key_answers_no_question() {
    let mut fixture = Fixture::new();
    let id = fixture.list("Elbe by bike").id;
    fixture.app_mut().select(Selection::List(id));
    fixture.press(KeyCode::Char('x'));
    fixture.key(KeyEvent::new(KeyCode::Char('y'), KeyModifiers::CONTROL));
    assert_eq!(fixture.app().mode(), Mode::Confirm);
    assert_eq!(fixture.stored().lists.len(), 3);
}

#[test]
fn the_filter_and_the_help_are_no_dialogs() {
    let mut fixture = Fixture::new();
    let enter = KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE);
    for overlay in [Overlay::Filter, Overlay::Help] {
        fixture.app_mut().overlay = Some(overlay.clone());
        assert!(!fixture.app().in_dialog());
        assert_eq!(fixture.app_mut().dialog_key(enter), None);
        assert_eq!(fixture.app().overlay, Some(overlay));
    }
}

#[test]
fn the_mouse_does_nothing_while_a_dialog_is_open() {
    let mut fixture = item_picker();
    fixture.app_mut().mouse.layout.screen = Rect::new(0, 0, 80, 26);
    let before = fixture.app().overlay.clone();
    for kind in [
        MouseEventKind::Down(MouseButton::Left),
        MouseEventKind::ScrollDown,
    ] {
        let event = MouseEvent {
            kind,
            column: 1,
            row: 1,
            modifiers: KeyModifiers::NONE,
        };
        assert_eq!(fixture.app_mut().mouse(event), None);
    }
    assert_eq!(fixture.app().overlay, before);
    assert_eq!(fixture.app().mode(), Mode::Pick);
}
