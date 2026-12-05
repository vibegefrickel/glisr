//! The dialogs: the picker over the right pane, the item form, a prompt and a question in the
//! message row.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::style::Modifier;

use super::*;
use crate::{
    model::{ClosetCategoryId, Grams, Item, ItemId},
    tui::gear::app::tests::library,
};

fn press(app: &mut App, code: KeyCode) {
    app.dialog_key(KeyEvent::new(code, KeyModifiers::NONE));
}

fn type_text(app: &mut App, text: &str) {
    for character in text.chars() {
        press(app, KeyCode::Char(character));
    }
}

/// The item picker of `Bavarian Forest`.
fn item_picker() -> App {
    let mut app = content_app(Selection::List(ListId(1)));
    app.apply(Action::Add);
    app
}

/// The item form of a new item in the closet, on the heading `Shelter`.
fn new_item_form() -> App {
    let mut app = content_app(Selection::Closet);
    app.apply(Action::Add);
    app
}

#[test]
fn the_picker_shows_its_title_the_filter_and_the_choices_over_the_right_pane() {
    let mut app = item_picker();
    type_text(&mut app, "t");
    let terminal = drawn(&mut app, 80, 26);
    let text = screen(&terminal);
    for part in [
        "Add an item",
        "› t",
        "Tarp",
        "312 g",
        "enter take · esc cancel",
    ] {
        assert!(text.contains(part), "{part} is missing{}", shown(&terminal));
    }
    assert!(
        row_of(&terminal, 24).starts_with(" PICK "),
        "{}",
        shown(&terminal)
    );
    let (x, y) = find(&terminal, "Tarp");
    assert_eq!(
        cell(&terminal, x, y).bg,
        frame::accent(),
        "the first choice is selected"
    );
    let (_, rule) = find(&terminal, "› t");
    assert_eq!(cell(&terminal, x, rule + 1).symbol(), "─");
    let (x, _) = find(&terminal, "› t");
    assert!(
        x > 34,
        "the picker sits over the right pane{}",
        shown(&terminal)
    );
}

#[test]
fn the_picker_says_so_when_nothing_matches() {
    let mut app = content_app(Selection::Closet);
    app.apply(Action::Down);
    app.apply(Action::Merge);
    type_text(&mut app, "nothing");
    let terminal = drawn(&mut app, 80, 26);
    assert!(
        screen(&terminal).contains("no match"),
        "{}",
        shown(&terminal)
    );
}

/// The app with 14 items in the closet and the item picker of `Bavarian Forest` open.
fn long_item_picker() -> App {
    let mut library = library();
    for id in 9..=14 {
        library.items.push(Item {
            id: ItemId(id),
            name: format!("Spare part {id}"),
            description: String::new(),
            weight: Grams::new(5),
            closet_category: ClosetCategoryId(3),
        });
    }
    let mut app = App::new(library, FrameLayout::Maximal);
    app.select(Selection::List(ListId(1)));
    app.pane = Pane::Content;
    app.apply(Action::Add);
    app
}

#[test]
fn the_picker_shows_ten_choices_and_scrolls_with_the_cursor() {
    let mut app = long_item_picker();
    let terminal = drawn(&mut app, 120, 40);
    let text = screen(&terminal);
    assert!(text.contains("Spare part 10"), "{}", shown(&terminal));
    assert!(!text.contains("Spare part 11"), "{}", shown(&terminal));
    for _ in 0..13 {
        press(&mut app, KeyCode::Down);
    }
    let terminal = drawn(&mut app, 120, 40);
    assert!(
        screen(&terminal).contains("Spare part 14"),
        "{}",
        shown(&terminal)
    );
    let (_, filter) = find(&terminal, "› ");
    let first = row_of(&terminal, filter + 2);
    assert!(first.contains("Pot"), "{}", shown(&terminal));
}

#[test]
fn a_short_pane_keeps_the_cursor_of_the_picker_in_view() {
    let mut app = long_item_picker();
    for _ in 0..8 {
        press(&mut app, KeyCode::Down);
    }
    let terminal = drawn(&mut app, 120, 16);
    let (x, y) = find(&terminal, "Spare part 9");
    assert_eq!(
        cell(&terminal, x, y).bg,
        frame::accent(),
        "{}",
        shown(&terminal)
    );
    assert!(
        !screen(&terminal).contains("Spare part 10"),
        "{}",
        shown(&terminal)
    );
}

#[test]
fn the_form_shows_four_fields_and_the_label_of_the_focus_in_the_accent() {
    let mut app = new_item_form();
    type_text(&mut app, "Mug");
    let terminal = drawn(&mut app, 80, 26);
    let text = screen(&terminal);
    for part in [
        "New item",
        "name         Mug",
        "description",
        "weight (g)",
        "category     Shelter",
        "tab next · ^s save · ^g editor · esc cancel",
    ] {
        assert!(text.contains(part), "{part} is missing{}", shown(&terminal));
    }
    let (x, y) = find(&terminal, "name ");
    let label = cell(&terminal, x, y);
    assert_eq!(label.fg, frame::accent());
    assert!(label.modifier.contains(Modifier::BOLD));
    let (x, y) = find(&terminal, "weight (g)");
    assert_ne!(cell(&terminal, x, y).fg, frame::accent());
    assert!(
        row_of(&terminal, 24).starts_with(" EDIT "),
        "{}",
        shown(&terminal)
    );
}

#[test]
fn the_category_field_shows_its_key_and_a_new_closet_category() {
    let mut app = new_item_form();
    press(&mut app, KeyCode::BackTab);
    let terminal = drawn(&mut app, 80, 26);
    assert!(
        screen(&terminal).contains("category     Shelter  enter: pick"),
        "{}",
        shown(&terminal)
    );
    press(&mut app, KeyCode::Enter);
    type_text(&mut app, "Electronics");
    let terminal = drawn(&mut app, 120, 40);
    let text = screen(&terminal);
    assert!(text.contains("Closet category"), "{}", shown(&terminal));
    assert!(
        text.contains("New closet category \"Electronics\""),
        "{}",
        shown(&terminal)
    );
    assert!(
        text.contains("New item"),
        "the form stays under the picker{}",
        shown(&terminal)
    );
}

#[test]
fn the_form_of_an_item_shows_its_values() {
    let mut app = content_app(Selection::Closet);
    app.apply(Action::Down);
    app.apply(Action::Edit);
    let terminal = drawn(&mut app, 80, 26);
    let text = screen(&terminal);
    for part in ["Edit item", "name         Tarp", "DCF 2.5 x 3 m", "312"] {
        assert!(text.contains(part), "{part} is missing{}", shown(&terminal));
    }
}

#[test]
fn a_prompt_shows_its_label_and_its_text_in_the_message_row() {
    let mut app = app_on(Selection::Lists);
    app.apply(Action::Add);
    type_text(&mut app, "Coast");
    let terminal = drawn(&mut app, 80, 26);
    let message = row_of(&terminal, 25);
    assert!(message.contains("new list: Coast"), "{message}");
    assert!(
        message.contains("enter save · ^g editor · esc cancel"),
        "{message}"
    );
    assert!(
        row_of(&terminal, 24).starts_with(" EDIT "),
        "{}",
        shown(&terminal)
    );
}

#[test]
fn the_error_of_a_prompt_that_stays_open_takes_the_place_of_the_label() {
    let mut app = app_on(Selection::Lists);
    app.apply(Action::Add);
    type_text(&mut app, "  ");
    press(&mut app, KeyCode::Enter);
    let terminal = drawn(&mut app, 80, 26);
    let message = row_of(&terminal, 25);
    assert!(message.contains("the name is empty: "), "{message}");
    assert!(!message.contains("new list: "), "{message}");
}

#[test]
fn a_question_shows_its_text_and_its_answers_in_the_message_row() {
    let mut app = app_on(Selection::List(ListId(1)));
    app.apply(Action::Remove);
    let terminal = drawn(&mut app, 80, 26);
    let message = row_of(&terminal, 25);
    assert!(
        message.contains("remove the list Bavarian Forest"),
        "{message}"
    );
    assert!(message.contains("y remove"), "{message}");
    assert!(message.contains("esc keep"), "{message}");
    assert!(
        row_of(&terminal, 24).starts_with(" CONFIRM "),
        "{}",
        shown(&terminal)
    );
}

#[test]
fn every_dialog_draws_on_every_size_and_layout_and_on_a_tiny_screen() {
    let dialogs: [fn() -> App; 2] = [item_picker, new_item_form];
    for open in dialogs {
        for layout in LAYOUTS {
            for (width, height) in SIZES.into_iter().chain([(12, 6), (3, 3)]) {
                let mut app = open();
                app.panes = frame::Panes::new(layout, true);
                drawn(&mut app, width, height);
            }
        }
    }
}

/// `e` on the list `Bavarian Forest` in the left pane, then `lines` below its note, each after
/// Alt-Enter.
fn description_draft(lines: &[&str]) -> App {
    let mut app = content_app(Selection::List(ListId(1)));
    app.pane = Pane::Lists;
    app.apply(Action::Edit);
    for line in lines {
        app.dialog_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::ALT));
        type_text(&mut app, line);
    }
    app
}

#[test]
fn the_description_draft_grows_over_more_rows_of_the_message_row() {
    let mut app = description_draft(&["Day 2", "Day 3"]);
    let terminal = drawn(&mut app, 80, 26);
    assert_eq!(
        row_of(&terminal, 23).trim(),
        "❯ Three days on the ridge.",
        "{}",
        shown(&terminal)
    );
    assert_eq!(row_of(&terminal, 24).trim(), "Day 2");
    assert_eq!(row_of(&terminal, 25).trim(), "Day 3");
    let bar = row_of(&drawn(&mut app, 140, 26), 22);
    assert!(
        bar.contains("enter save · ⌥enter newline · ^g editor · esc cancel"),
        "the bar shows the keys of the draft: {bar}"
    );
    press(&mut app, KeyCode::Esc);
    let terminal = drawn(&mut app, 80, 26);
    assert!(
        row_of(&terminal, 24).contains("3 lists"),
        "the bar goes back down{}",
        shown(&terminal)
    );
}

#[test]
fn a_draft_taller_than_a_third_of_the_screen_keeps_the_cursor_row_in_view() {
    let days: Vec<String> = (2..=12).map(|day| format!("Day {day}")).collect();
    let days: Vec<&str> = days.iter().map(String::as_str).collect();
    let mut app = description_draft(&days);
    let terminal = drawn(&mut app, 80, 26);
    // 26 / 3 = 8 rows for the draft, below the bar on row 17.
    assert!(
        row_of(&terminal, 17).contains("EDIT"),
        "{}",
        shown(&terminal)
    );
    assert_eq!(
        row_of(&terminal, 18).trim(),
        "Day 5",
        "{}",
        shown(&terminal)
    );
    assert_eq!(
        row_of(&terminal, 25).trim(),
        "Day 12",
        "{}",
        shown(&terminal)
    );
}
