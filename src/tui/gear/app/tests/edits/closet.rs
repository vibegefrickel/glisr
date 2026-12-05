//! The edits in the closet: the item form, the closet categories, the moves and the merges.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::{Fixture, closet_category_named, item_named};
use crate::model::ClosetPlace;
use crate::tui::command::Command;
use crate::tui::gear::app::{
    ContentLine, FormField, Mode, Overlay, Selection, edit::FALLBACK_CATEGORY,
};

/// The fixture with the closet open and the cursor on the item with `name`.
fn on_item(name: &str) -> Fixture {
    let mut fixture = Fixture::new();
    fixture.open(Selection::Closet);
    let id = fixture.item(name).id;
    fixture.cursor_on(ContentLine::Item(id));
    fixture
}

/// The fixture with the closet open and the cursor on the heading of `name`.
fn on_heading(name: &str) -> Fixture {
    let mut fixture = Fixture::new();
    fixture.open(Selection::Closet);
    let id = fixture.closet_category(name).id;
    fixture.cursor_on(ContentLine::ClosetCategory(id));
    fixture
}

/// The field of the open form with the focus.
fn field(fixture: &Fixture) -> FormField {
    let Some(Overlay::Form(form)) = &fixture.app().overlay else {
        panic!("no form");
    };
    form.field
}

#[test]
fn a_saves_a_new_item_in_the_closet_category_of_the_cursor() {
    let mut fixture = on_item("Stove");
    fixture.press(KeyCode::Char('a'));
    assert_eq!(fixture.app().mode(), Mode::Edit);
    fixture.keys("Mug");
    fixture.press(KeyCode::Tab);
    fixture.keys("Ti 450 ml");
    fixture.press(KeyCode::Tab);
    fixture.keys("7x0");
    fixture.control('s');
    assert!(fixture.closed());
    let stored = fixture.stored();
    let mug = item_named(&stored, "Mug");
    assert_eq!(mug.description, "Ti 450 ml");
    assert_eq!(mug.weight.value(), 70, "the weight takes digits only");
    assert_eq!(mug.closet_category, fixture.closet_category("Kitchen").id);
    assert_eq!(fixture.line(), Some(ContentLine::Item(mug.id)));
}

#[test]
fn the_form_needs_a_name_and_a_weight_and_stays_open() {
    let mut fixture = on_item("Stove");
    fixture.press(KeyCode::Char('a'));
    fixture.control('s');
    assert_eq!(fixture.error(), Some("the name is empty"));
    assert!(!fixture.closed());
    fixture.keys("Mug");
    fixture.control('s');
    assert_eq!(fixture.error(), Some("the weight is empty"));
    fixture.press(KeyCode::Tab);
    fixture.press(KeyCode::Tab);
    fixture.keys("99999999999");
    fixture.control('s');
    assert_eq!(fixture.error(), Some("the weight is too large"));
    assert!(!fixture.closed());
    assert_eq!(fixture.stored().items.len(), 8);
}

#[test]
fn enter_moves_to_the_next_field_and_shift_tab_moves_back() {
    let mut fixture = on_item("Stove");
    fixture.press(KeyCode::Char('a'));
    assert_eq!(field(&fixture), FormField::Name);
    fixture.press(KeyCode::Enter);
    assert_eq!(field(&fixture), FormField::Description);
    fixture.press(KeyCode::Enter);
    fixture.press(KeyCode::Enter);
    assert_eq!(field(&fixture), FormField::ClosetCategory);
    fixture.press(KeyCode::Tab);
    assert_eq!(field(&fixture), FormField::Name);
    fixture.press(KeyCode::BackTab);
    assert_eq!(field(&fixture), FormField::ClosetCategory);
    fixture.press(KeyCode::Char('z'));
    assert_eq!(field(&fixture), FormField::ClosetCategory);
}

#[test]
fn enter_on_the_closet_category_opens_the_picker_and_its_choice_saves() {
    let mut fixture = on_item("Stove");
    fixture.press(KeyCode::Char('a'));
    fixture.keys("Mug");
    fixture.press(KeyCode::Tab);
    fixture.press(KeyCode::Tab);
    fixture.keys("70");
    fixture.press(KeyCode::Tab);
    fixture.press(KeyCode::Enter);
    assert_eq!(fixture.app().mode(), Mode::Pick);
    let Some(Overlay::Form(form)) = &fixture.app().overlay else {
        panic!("no form");
    };
    assert_eq!(form.picker.as_ref().unwrap().cursor, 1, "on Kitchen");
    fixture.keys("cloth");
    fixture.press(KeyCode::Enter);
    assert!(fixture.closed());
    let mug = item_named(&fixture.stored(), "Mug").closet_category;
    assert_eq!(mug, fixture.closet_category("Clothing").id);
}

#[test]
fn the_form_picker_offers_a_new_closet_category_after_the_others() {
    let mut fixture = on_item("Stove");
    fixture.press(KeyCode::Char('a'));
    fixture.keys("Lamp\t\t40\t");
    fixture.press(KeyCode::Enter);
    fixture.keys("Electronics");
    fixture.press(KeyCode::Enter);
    let stored = fixture.stored();
    let electronics = closet_category_named(&stored, "Electronics").id;
    assert_eq!(item_named(&stored, "Lamp").closet_category, electronics);
    assert_eq!(stored.closet_categories.len(), 4);
}

#[test]
fn esc_closes_the_picker_of_the_form_and_then_the_form() {
    let mut fixture = on_item("Stove");
    fixture.press(KeyCode::Char('a'));
    fixture.keys("Mug\t\t70\t");
    fixture.press(KeyCode::Enter);
    fixture.press(KeyCode::Esc);
    assert_eq!(fixture.app().mode(), Mode::Edit);
    fixture.press(KeyCode::Esc);
    assert!(fixture.closed());
    assert_eq!(fixture.stored().items.len(), 8);
}

#[test]
fn e_edits_the_item_under_the_cursor() {
    let mut fixture = on_item("Pot");
    fixture.press(KeyCode::Char('e'));
    fixture.keys("\t");
    fixture.control('u');
    fixture.keys("900 ml\t");
    fixture.press(KeyCode::Backspace);
    fixture.control('s');
    let pot = fixture.item("Pot");
    assert_eq!(pot.description, "900 ml");
    assert_eq!(pot.weight.value(), 10);
    assert_eq!(fixture.line(), Some(ContentLine::Item(pot.id)));
    assert_eq!(fixture.stored(), fixture.app().library);
}

#[test]
fn e_on_a_heading_does_nothing() {
    let mut fixture = on_heading("Kitchen");
    fixture.press(KeyCode::Char('e'));
    fixture.command(Command::Merge);
    assert!(fixture.closed());
}

#[test]
fn a_on_an_empty_closet_puts_the_item_into_miscellaneous() {
    let mut fixture = Fixture::empty();
    fixture.open(Selection::Closet);
    fixture.press(KeyCode::Char('a'));
    let Some(Overlay::Form(form)) = &fixture.app().overlay else {
        panic!("no form");
    };
    assert_eq!(
        form.closet_category,
        ClosetPlace::New(FALLBACK_CATEGORY.to_owned())
    );
    fixture.keys("Spork\t\t12");
    fixture.control('s');
    let stored = fixture.stored();
    let spork = item_named(&stored, "Spork");
    assert_eq!(stored.closet_categories[0].name, FALLBACK_CATEGORY);
    assert_eq!(spork.closet_category, stored.closet_categories[0].id);
    assert_eq!(fixture.line(), Some(ContentLine::Item(spork.id)));
}

#[test]
fn a_capital_adds_a_closet_category_and_r_renames_it() {
    let mut fixture = on_item("Stove");
    fixture.keys("AElectronic");
    fixture.press(KeyCode::Enter);
    let id = fixture.closet_category("Electronic").id;
    assert_eq!(fixture.line(), Some(ContentLine::ClosetCategory(id)));
    fixture.keys("Rs");
    fixture.press(KeyCode::Enter);
    assert_eq!(fixture.closet_category("Electronics").id, id);
    assert_eq!(fixture.line(), Some(ContentLine::ClosetCategory(id)));
    assert_eq!(fixture.stored(), fixture.app().library);
}

#[test]
fn a_closet_category_name_that_exists_is_an_error_before_the_store() {
    let mut fixture = on_item("Tarp");
    let before = fixture.app().library.clone();
    fixture.press(KeyCode::Char('R'));
    fixture.control('u');
    fixture.keys("kitchen");
    fixture.press(KeyCode::Enter);
    assert_eq!(fixture.error(), Some("the closet category kitchen exists"));
    assert_eq!(fixture.prompt_text(), Some("kitchen"));
    fixture.press(KeyCode::Esc);
    assert!(fixture.closed());
    fixture.keys("ACLOTHING");
    fixture.press(KeyCode::Enter);
    assert_eq!(fixture.error(), Some("the closet category CLOTHING exists"));
    assert_eq!(fixture.app().library, before);
    assert_eq!(fixture.stored(), before);
}

#[test]
fn r_can_change_the_case_of_the_own_name() {
    let mut fixture = on_item("Tarp");
    let id = fixture.closet_category("Shelter").id;
    fixture.press(KeyCode::Char('R'));
    fixture.control('u');
    fixture.keys("SHELTER");
    fixture.press(KeyCode::Enter);
    assert_eq!(fixture.error(), None);
    assert_eq!(fixture.closet_category("SHELTER").id, id);
}

#[test]
fn c_on_an_item_moves_it_to_the_picked_closet_category() {
    let mut fixture = on_item("Tarp");
    fixture.press(KeyCode::Char('c'));
    fixture.keys("kitch");
    fixture.press(KeyCode::Enter);
    let tarp = fixture.item("Tarp");
    assert_eq!(tarp.closet_category, fixture.closet_category("Kitchen").id);
    assert_eq!(fixture.line(), Some(ContentLine::Item(tarp.id)));
    assert_eq!(fixture.stored(), fixture.app().library);
}

#[test]
fn c_on_a_heading_merges_the_closet_category_into_the_picked_one() {
    let mut fixture = on_heading("Kitchen");
    fixture.press(KeyCode::Char('c'));
    let Some(Overlay::Picker(picker)) = &fixture.app().overlay else {
        panic!("no picker");
    };
    let names: Vec<String> = fixture
        .app()
        .picker_choices(picker)
        .into_iter()
        .map(|choice| choice.label)
        .collect();
    assert_eq!(names, ["Shelter", "Clothing"]);
    fixture.press(KeyCode::Enter);
    let shelter = fixture.closet_category("Shelter").id;
    let stored = fixture.stored();
    assert_eq!(stored.closet_categories.len(), 2);
    assert_eq!(item_named(&stored, "Stove").closet_category, shelter);
    assert_eq!(fixture.line(), Some(ContentLine::ClosetCategory(shelter)));
}

#[test]
fn merge_merges_the_item_into_the_picked_item() {
    let mut fixture = on_item("Stakes");
    fixture.command(Command::Merge);
    fixture.keys("tarp");
    fixture.press(KeyCode::Enter);
    let stored = fixture.stored();
    assert!(stored.items.iter().all(|item| item.name != "Stakes"));
    let tarp = item_named(&stored, "Tarp").id;
    let forest = super::list_named(&stored, "Bavarian Forest");
    let shelter = super::category_named(forest, "Shelter");
    assert_eq!(shelter.rows[1].item, tarp);
    assert_eq!(fixture.line(), Some(ContentLine::Item(tarp)));
}

#[test]
fn x_on_an_item_names_its_rows_and_y_removes_it_with_them() {
    let mut fixture = on_item("Quilt");
    fixture.press(KeyCode::Char('x'));
    let Some(Overlay::Question(question)) = &fixture.app().overlay else {
        panic!("no question");
    };
    assert_eq!(question.text, "remove the item Quilt with 3 rows");
    fixture.press(KeyCode::Char('y'));
    let stored = fixture.stored();
    assert_eq!(stored.items.len(), 7);
    assert_eq!(
        super::list_named(&stored, "Winter overnighter").categories[0]
            .rows
            .len(),
        1
    );
    let kitchen = fixture.closet_category("Kitchen").id;
    assert_eq!(fixture.line(), Some(ContentLine::ClosetCategory(kitchen)));
}

#[test]
fn x_on_a_closet_category_with_items_asks_and_moves_them_to_miscellaneous() {
    let mut fixture = on_heading("Clothing");
    fixture.press(KeyCode::Char('x'));
    let Some(Overlay::Question(question)) = &fixture.app().overlay else {
        panic!("no question");
    };
    assert_eq!(
        question.text,
        "remove the closet category Clothing and move 2 items to Miscellaneous"
    );
    fixture.press(KeyCode::Char('y'));
    let stored = fixture.stored();
    let fallback = closet_category_named(&stored, FALLBACK_CATEGORY).id;
    assert_eq!(item_named(&stored, "Wool socks").closet_category, fallback);
    assert_eq!(fixture.stored(), fixture.app().library);
}

#[test]
fn x_on_an_empty_closet_category_removes_it_at_once() {
    let mut fixture = on_heading("Clothing");
    fixture.keys("AEmpty");
    fixture.press(KeyCode::Enter);
    fixture.press(KeyCode::Char('x'));
    assert!(fixture.closed());
    assert_eq!(fixture.stored().closet_categories.len(), 3);
}

#[test]
fn a_shifted_letter_in_the_form_types_into_the_field() {
    let mut fixture = on_item("Stove");
    fixture.press(KeyCode::Char('a'));
    fixture.key(KeyEvent::new(KeyCode::Char('M'), KeyModifiers::SHIFT));
    let Some(Overlay::Form(form)) = &fixture.app().overlay else {
        panic!("no form");
    };
    assert_eq!(form.name.text(), "M");
}

#[test]
fn x_on_a_closet_category_with_one_item_names_it_in_the_singular() {
    let mut fixture = on_item("Tarp");
    fixture.keys("AElectronics");
    fixture.press(KeyCode::Enter);
    let tarp = fixture.item("Tarp").id;
    fixture.cursor_on(ContentLine::Item(tarp));
    fixture.keys("celectr");
    fixture.press(KeyCode::Enter);
    let electronics = fixture.closet_category("Electronics").id;
    fixture.cursor_on(ContentLine::ClosetCategory(electronics));
    fixture.press(KeyCode::Char('x'));
    let Some(Overlay::Question(question)) = &fixture.app().overlay else {
        panic!("no question");
    };
    assert_eq!(
        question.text,
        "remove the closet category Electronics and move 1 item to Miscellaneous"
    );
}

#[test]
fn x_on_miscellaneous_with_items_is_an_error_without_a_question() {
    let mut fixture = on_heading("Clothing");
    fixture.keys("xy");
    let fallback = fixture.closet_category(FALLBACK_CATEGORY).id;
    fixture.cursor_on(ContentLine::ClosetCategory(fallback));
    let before = fixture.stored();
    fixture.press(KeyCode::Char('x'));
    assert!(fixture.closed());
    assert_eq!(
        fixture.error(),
        Some("Miscellaneous keeps its items, move them to another closet category first")
    );
    assert_eq!(fixture.stored(), before);
}
