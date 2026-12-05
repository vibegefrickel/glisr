//! The edits of a whole list: `a` `R` `e` `s` `i` `x` in the left pane and in the lists table,
//! and `i` in the list view.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::{Fixture, list_named};
use crate::tui::command::Command;
use crate::{
    model::ListKind,
    tui::gear::app::{
        ContentLine, Mode, Overlay, Pane, Picker, Selection,
        picker::{Pick, PickerKind},
    },
};

/// The fixture with the cursor of the left pane on the list with `name`.
fn on_entry(name: &str) -> Fixture {
    let mut fixture = Fixture::new();
    let id = fixture.list(name).id;
    fixture.app_mut().select(Selection::List(id));
    fixture
}

#[test]
fn a_in_the_lists_table_adds_a_list_and_puts_the_cursor_on_it() {
    let mut fixture = Fixture::new();
    fixture.open(Selection::Lists);
    fixture.press(KeyCode::Char('a'));
    assert_eq!(fixture.app().mode(), Mode::Edit);
    fixture.keys("Coast to coast");
    fixture.press(KeyCode::Enter);
    assert!(fixture.closed());
    let id = list_named(&fixture.stored(), "Coast to coast").id;
    assert_eq!(fixture.list("Coast to coast").id, id);
    assert_eq!(fixture.line(), Some(ContentLine::List(id)));
    assert_eq!(fixture.app().pane, Pane::Content);
}

#[test]
fn a_on_the_lists_entry_of_the_left_pane_adds_a_list() {
    let mut fixture = Fixture::new();
    fixture.app_mut().select(Selection::Lists);
    fixture.keys("aCoast");
    fixture.press(KeyCode::Enter);
    let id = fixture.list("Coast").id;
    assert_eq!(fixture.app().selection(), Selection::Lists);
    assert_eq!(fixture.line(), Some(ContentLine::List(id)));
}

#[test]
fn a_on_a_list_entry_or_the_closet_entry_does_nothing() {
    let mut fixture = on_entry("Bavarian Forest");
    fixture.press(KeyCode::Char('a'));
    assert!(fixture.closed());
    fixture.app_mut().select(Selection::Closet);
    fixture.press(KeyCode::Char('a'));
    fixture.press(KeyCode::Char('x'));
    assert!(fixture.closed());
}

#[test]
fn an_empty_name_is_an_error_and_writes_nothing() {
    let mut fixture = Fixture::new();
    fixture.open(Selection::Lists);
    fixture.keys("a   ");
    fixture.press(KeyCode::Enter);
    assert_eq!(fixture.error(), Some("the name is empty"));
    assert_eq!(fixture.prompt_text(), Some("   "));
    assert_eq!(fixture.stored().lists.len(), 3);
}

#[test]
fn r_renames_the_list_of_the_left_pane_and_keeps_the_cursor() {
    let mut fixture = on_entry("Bavarian Forest");
    let id = fixture.list("Bavarian Forest").id;
    fixture.press(KeyCode::Char('R'));
    let Some(Overlay::Prompt(prompt)) = &fixture.app().overlay else {
        panic!("no prompt");
    };
    assert_eq!(prompt.field.text(), "Bavarian Forest");
    fixture.keys(" 2026");
    fixture.press(KeyCode::Enter);
    assert_eq!(list_named(&fixture.stored(), "Bavarian Forest 2026").id, id);
    assert_eq!(fixture.app().selection(), Selection::List(id));
}

#[test]
fn r_in_the_lists_table_renames_the_list_under_the_cursor() {
    let mut fixture = Fixture::new();
    fixture.open(Selection::Lists);
    let id = fixture.list("Elbe by bike").id;
    fixture.cursor_on(ContentLine::List(id));
    fixture.press(KeyCode::Char('R'));
    fixture.control('u');
    fixture.keys("Elbe");
    fixture.press(KeyCode::Enter);
    assert_eq!(fixture.list("Elbe").id, id);
    assert_eq!(fixture.line(), Some(ContentLine::List(id)));
}

#[test]
fn e_sets_the_description_and_an_empty_description_is_valid() {
    let mut fixture = on_entry("Winter overnighter");
    fixture.press(KeyCode::Char('e'));
    fixture.keys(", two nights");
    fixture.press(KeyCode::Enter);
    let stored = fixture.stored();
    let winter = list_named(&stored, "Winter overnighter");
    assert_eq!(winter.description, "Snow camp, two nights");
    fixture.press(KeyCode::Char('e'));
    fixture.control('u');
    fixture.press(KeyCode::Enter);
    assert_eq!(fixture.list("Winter overnighter").description, "");
    assert_eq!(fixture.error(), None);
}

#[test]
fn alt_enter_and_shift_enter_break_the_line_of_the_description() {
    let mut fixture = on_entry("Winter overnighter");
    fixture.press(KeyCode::Char('e'));
    for modifier in [KeyModifiers::ALT, KeyModifiers::SHIFT] {
        fixture.key(KeyEvent::new(KeyCode::Enter, modifier));
        assert!(!fixture.closed(), "{modifier:?} keeps the draft open");
    }
    fixture.keys("Day 2");
    // Up goes to the empty middle line, and the text goes there.
    fixture.press(KeyCode::Up);
    fixture.keys("Day 1");
    fixture.press(KeyCode::Enter);
    assert!(fixture.closed());
    assert_eq!(
        fixture.list("Winter overnighter").description,
        "Snow camp\nDay 1\nDay 2"
    );
}

#[test]
fn alt_enter_in_a_name_writes_the_name() {
    let mut fixture = on_entry("Winter overnighter");
    fixture.press(KeyCode::Char('R'));
    fixture.control('u');
    fixture.keys("Snow camp");
    fixture.key(KeyEvent::new(KeyCode::Enter, KeyModifiers::ALT));
    assert!(fixture.closed());
    assert_eq!(fixture.app().selected_list().unwrap().name, "Snow camp");
}

#[test]
fn s_stars_the_list_and_the_cursor_follows_it_into_the_starred_group() {
    let mut fixture = on_entry("Winter overnighter");
    let id = fixture.list("Winter overnighter").id;
    fixture.press(KeyCode::Char('s'));
    assert!(fixture.list("Winter overnighter").starred);
    assert!(list_named(&fixture.stored(), "Winter overnighter").starred);
    assert_eq!(fixture.app().selection(), Selection::List(id));
    assert_eq!(fixture.app().starred, 3);
    fixture.press(KeyCode::Char('s'));
    assert!(!fixture.list("Winter overnighter").starred);
    assert_eq!(fixture.app().selection(), Selection::List(id));
}

#[test]
fn x_asks_and_y_removes_the_list_and_the_cursor_goes_to_the_neighbour() {
    let mut fixture = on_entry("Bavarian Forest");
    let index = fixture.app().entry_cursor;
    fixture.press(KeyCode::Char('x'));
    let Some(Overlay::Question(question)) = &fixture.app().overlay else {
        panic!("no question");
    };
    assert_eq!(question.text, "remove the list Bavarian Forest");
    assert_eq!(fixture.app().mode(), Mode::Confirm);
    fixture.press(KeyCode::Char('n'));
    assert!(!fixture.closed(), "another key keeps the question");
    fixture.press(KeyCode::Char('y'));
    assert!(fixture.closed());
    assert_eq!(fixture.stored().lists.len(), 2);
    assert_eq!(fixture.app().entry_cursor, index);
    let elbe = fixture.list("Elbe by bike").id;
    assert_eq!(fixture.app().selection(), Selection::List(elbe));
    assert_eq!(fixture.app().content_cursor, 0);
}

#[test]
fn x_in_the_lists_table_removes_the_list_under_the_cursor() {
    let mut fixture = Fixture::new();
    fixture.open(Selection::Lists);
    fixture.press(KeyCode::Char('G'));
    fixture.keys("xy");
    assert_eq!(fixture.app().library.lists.len(), 2);
    assert_eq!(fixture.app().content_cursor, 1);
}

#[test]
fn esc_keeps_the_list() {
    let mut fixture = on_entry("Bavarian Forest");
    fixture.press(KeyCode::Char('x'));
    fixture.press(KeyCode::Esc);
    assert!(fixture.closed());
    assert_eq!(fixture.stored().lists.len(), 3);
}

#[test]
fn a_store_error_keeps_the_library_and_shows_in_the_message_row() {
    let mut fixture = on_entry("Winter overnighter");
    let id = fixture.list("Winter overnighter").id;
    // A second process removes the list behind the back of the app.
    fixture.store.remove_list(id).unwrap();
    let before = fixture.app().library.clone();
    fixture.press(KeyCode::Char('s'));
    assert!(
        fixture
            .error()
            .is_some_and(|error| error.contains("does not exist")),
        "{:?}",
        fixture.error()
    );
    assert_eq!(fixture.app().library, before);
}

/// The open picker of the fixture.
fn picker(fixture: &Fixture) -> &Picker {
    match &fixture.app().overlay {
        Some(Overlay::Picker(picker)) => picker,
        other => panic!("no picker: {other:?}"),
    }
}

#[test]
fn i_opens_the_kind_picker_on_the_kind_of_the_list_with_a_glyph_per_kind() {
    let mut fixture = on_entry("Winter overnighter");
    let id = fixture.list("Winter overnighter").id;
    fixture.press(KeyCode::Char('i'));
    let open = picker(&fixture).clone();
    assert_eq!(open.kind, PickerKind::Kind(id));
    assert_eq!(open.title(), "List kind");
    let choices = fixture.app().picker_choices(&open);
    assert_eq!(choices.len(), 12);
    assert_eq!(choices[open.cursor].pick, Pick::Kind(ListKind::Gear));
    assert_eq!(choices[11].label, "\u{f046e} fastpack");
    assert_eq!(choices[0].label, "\u{f09f1} spring");
    assert_eq!(choices[7].label, "\u{f06ef} first aid");
    assert!(choices.iter().all(|choice| choice.detail.is_empty()));
}

#[test]
fn enter_in_the_kind_picker_sets_the_kind_and_keeps_the_cursor() {
    let mut fixture = on_entry("Winter overnighter");
    let id = fixture.list("Winter overnighter").id;
    fixture.press(KeyCode::Char('i'));
    fixture.keys("win");
    let open = picker(&fixture).clone();
    let choices = fixture.app().picker_choices(&open);
    assert_eq!(choices.len(), 1);
    fixture.press(KeyCode::Enter);
    assert!(fixture.closed());
    assert_eq!(fixture.list("Winter overnighter").kind, ListKind::Winter);
    assert_eq!(
        list_named(&fixture.stored(), "Winter overnighter").kind,
        ListKind::Winter
    );
    assert_eq!(fixture.app().selection(), Selection::List(id));
    fixture.press(KeyCode::Char('i'));
    let open = picker(&fixture).clone();
    let choices = fixture.app().picker_choices(&open);
    assert_eq!(choices[open.cursor].pick, Pick::Kind(ListKind::Winter));
    fixture.press(KeyCode::Esc);
    assert!(fixture.closed());
    assert_eq!(fixture.list("Winter overnighter").kind, ListKind::Winter);
}

#[test]
fn i_works_in_the_lists_table_and_in_the_list_view() {
    let mut fixture = Fixture::new();
    fixture.open(Selection::Lists);
    let id = fixture.list("Bavarian Forest").id;
    fixture.cursor_on(ContentLine::List(id));
    fixture.press(KeyCode::Char('i'));
    assert_eq!(picker(&fixture).kind, PickerKind::Kind(id));
    fixture.keys("bike");
    fixture.press(KeyCode::Enter);
    assert_eq!(fixture.list("Bavarian Forest").kind, ListKind::Bike);
    assert_eq!(fixture.line(), Some(ContentLine::List(id)));
    fixture.open_list("Bavarian Forest");
    fixture.press(KeyCode::Char('i'));
    assert_eq!(picker(&fixture).kind, PickerKind::Kind(id));
    fixture.keys("hike");
    fixture.press(KeyCode::Enter);
    assert_eq!(fixture.list("Bavarian Forest").kind, ListKind::Hike);
}

#[test]
fn i_on_the_closet_or_the_lists_entry_opens_no_picker() {
    let mut fixture = Fixture::new();
    fixture.app_mut().select(Selection::Closet);
    fixture.press(KeyCode::Char('i'));
    assert!(fixture.closed());
    fixture.app_mut().select(Selection::Lists);
    fixture.press(KeyCode::Char('i'));
    assert!(fixture.closed());
    fixture.open(Selection::Closet);
    fixture.press(KeyCode::Char('i'));
    assert!(fixture.closed());
}

#[test]
fn template_marks_a_trip_list_and_the_lists_table_shows_the_templates_first_under_a_rule() {
    let mut fixture = Fixture::new();
    fixture.open(Selection::Lists);
    let ids =
        ["Bavarian Forest", "Winter overnighter", "Elbe by bike"].map(|name| fixture.list(name).id);
    let [forest, winter, elbe] = ids;
    assert!(
        fixture.list("Elbe by bike").template,
        "a name without a year is a template"
    );
    assert_eq!(fixture.app().content_lines(), ids.map(ContentLine::List));
    fixture.cursor_on(ContentLine::List(forest));
    fixture.command(Command::Template);
    assert!(!list_named(&fixture.stored(), "Bavarian Forest").template);
    assert_eq!(
        fixture.app().content_lines(),
        [
            ContentLine::List(winter),
            ContentLine::List(elbe),
            ContentLine::Blank,
            ContentLine::List(forest),
        ]
    );
    assert_eq!(
        fixture.line(),
        Some(ContentLine::List(forest)),
        "the cursor follows"
    );
    fixture.command(Command::Template);
    assert!(fixture.list("Bavarian Forest").template);
    assert_eq!(fixture.app().content_lines(), ids.map(ContentLine::List));
    // `:template` in the left pane marks the selected list too.
    let mut fixture = on_entry("Winter overnighter");
    fixture.command(Command::Template);
    assert!(!fixture.list("Winter overnighter").template);
}
