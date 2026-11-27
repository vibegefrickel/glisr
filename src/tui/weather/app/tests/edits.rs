//! The place edits: rename, remove, star and move, and the text input of the dialogs.

use super::*;

fn titles(app: &App) -> Vec<String> {
    (0..app.order.len())
        .map(|index| app.place_at(index).unwrap().title())
        .collect()
}

/// The names of the places in the order of the file.
fn file_order(app: &App) -> Vec<String> {
    app.places
        .iter()
        .map(|place| {
            place
                .name
                .as_ref()
                .map_or_else(|| "-".to_owned(), |_| place.short_name())
        })
        .collect()
}

fn select(app: &mut App, name: &str) {
    let index = (0..app.order.len())
        .find(|&index| app.place_at(index).unwrap().short_name() == name)
        .unwrap();
    app.select_place(index);
}

#[test]
fn s_moves_the_place_to_the_starred_places_and_the_cursor_follows() {
    let mut app = app();
    select(&mut app, "Bergdorf");
    assert_eq!(app.apply(Action::Star), Some(Command::Save));
    assert_eq!(app.starred, 2);
    assert_eq!(
        titles(&app),
        [
            "Leipzig, Saxony",
            "Bergdorf, Hills",
            "Talheim, Example Region",
            "53.5507, 9.9930"
        ]
    );
    assert_eq!(app.selected_place().unwrap().short_name(), "Bergdorf");
    assert_eq!(file_order(&app), ["Talheim", "Leipzig", "Bergdorf", "-"]);
}

#[test]
fn f_again_moves_the_place_back_to_its_place_in_the_file_order() {
    let mut app = app();
    select(&mut app, "Leipzig");
    app.apply(Action::Star);
    assert_eq!(app.starred, 0);
    assert_eq!(app.place_cursor, 1);
    assert_eq!(
        titles(&app)[..3],
        [
            "Talheim, Example Region",
            "Leipzig, Saxony",
            "Bergdorf, Hills"
        ]
    );
}

#[test]
fn f_works_in_the_weather_pane_too() {
    let mut app = app();
    app.pane = Pane::Weather;
    assert_eq!(app.apply(Action::Star), Some(Command::Save));
    assert_eq!(app.starred, 0);
}

#[test]
fn a_move_swaps_the_place_with_its_neighbor_in_the_group() {
    let mut app = app();
    select(&mut app, "Talheim");
    assert_eq!(app.apply(Action::MoveDown), Some(Command::Save));
    assert_eq!(file_order(&app), ["Bergdorf", "Leipzig", "Talheim", "-"]);
    assert_eq!(app.selected_place().unwrap().short_name(), "Talheim");
    assert_eq!(app.place_cursor, 2);
    assert_eq!(app.apply(Action::MoveUp), Some(Command::Save));
    assert_eq!(file_order(&app), ["Talheim", "Leipzig", "Bergdorf", "-"]);
    assert_eq!(app.place_cursor, 1);
}

#[test]
fn a_move_at_the_end_of_a_group_does_nothing() {
    let mut app = app();
    // The only starred place: both ends at once.
    assert_eq!(app.apply(Action::MoveDown), None);
    assert_eq!(app.apply(Action::MoveUp), None);
    // The first and the last place of the other group.
    select(&mut app, "Talheim");
    assert_eq!(app.apply(Action::MoveUp), None);
    app.select_place(3);
    assert_eq!(app.apply(Action::MoveDown), None);
    assert_eq!(file_order(&app), ["Talheim", "Leipzig", "Bergdorf", "-"]);
    assert_eq!(app.place_cursor, 3);
}

#[test]
fn the_edit_keys_without_places_do_nothing() {
    let mut app = App::new(Vec::new(), Layout::Maximal);
    for action in [
        Action::Star,
        Action::MoveDown,
        Action::MoveUp,
        Action::Rename,
        Action::Remove,
        Action::Yes,
    ] {
        assert_eq!(app.apply(action), None);
    }
    assert!(!app.in_dialog());
}

#[test]
fn a_key_without_a_dialog_does_nothing() {
    let mut app = app();
    assert_eq!(press(&mut app, KeyCode::Enter), None);
    assert_eq!(app.apply(Action::Yes), None);
    assert_eq!(app.apply(Action::Down), None);
}

#[test]
fn r_renames_the_place_and_keeps_its_coordinates() {
    let mut app = app();
    let id = app.selected_place().unwrap().id();
    assert_eq!(app.apply(Action::Rename), None);
    assert_eq!(app.mode(), Mode::Rename);
    assert_eq!(app.input.text(), "Leipzig, Saxony");
    for _ in 0.."Leipzig, Saxony".len() {
        press(&mut app, KeyCode::Backspace);
    }
    type_in(&mut app, " Bluff ");
    assert_eq!(press(&mut app, KeyCode::Enter), Some(Command::Save));
    let place = app.selected_place().unwrap();
    assert_eq!(place.name.as_deref(), Some("Bluff"));
    assert_eq!(place.id(), id);
    assert_eq!(app.mode(), Mode::Normal);
}

#[test]
fn an_empty_name_clears_the_name_and_esc_keeps_it() {
    let mut app = app();
    app.apply(Action::Rename);
    press(&mut app, KeyCode::Esc);
    assert_eq!(
        app.selected_place().unwrap().name.as_deref(),
        Some("Leipzig, Saxony")
    );
    app.apply(Action::Rename);
    app.input = TextField::default();
    assert_eq!(press(&mut app, KeyCode::Enter), Some(Command::Save));
    assert_eq!(app.selected_place().unwrap().title(), "51.3396, 12.3713");
    app.select_place(3);
    app.apply(Action::Rename);
    assert!(app.input.is_empty());
}

#[test]
fn a_rename_that_leaves_the_filter_keeps_the_cursor_in_range() {
    let mut app = app();
    app.set_filter("leipzig");
    app.apply(Action::Rename);
    app.input = TextField::default();
    type_in(&mut app, "x");
    press(&mut app, KeyCode::Enter);
    assert!(app.order.is_empty());
    assert_eq!(app.place_cursor, 0);
}

#[test]
fn x_asks_and_y_removes_the_place() {
    let mut app = app_with_forecasts();
    select(&mut app, "Bergdorf");
    let id = app.selected_place().unwrap().id();
    assert_eq!(app.apply(Action::Remove), None);
    assert_eq!(app.mode(), Mode::Confirm);
    assert_eq!(app.remove_text(), "remove Bergdorf, Hills");
    assert_eq!(
        press(&mut app, KeyCode::Char('y')),
        Some(Command::Removed(id.clone()))
    );
    assert_eq!(app.mode(), Mode::Normal);
    assert_eq!(app.places.len(), 3);
    assert!(!app.forecasts.contains_key(&id));
    assert_eq!(app.status.text, "removed Bergdorf, Hills");
    // The cursor stays at its position, now on the next place.
    assert_eq!(app.place_cursor, 2);
    assert_eq!(
        app.selected_place().unwrap().coordinates(),
        "53.5507, 9.9930"
    );
}

#[test]
fn x_then_esc_or_another_key_keeps_the_place() {
    let mut app = app();
    app.apply(Action::Remove);
    assert_eq!(press(&mut app, KeyCode::Char('n')), None);
    assert_eq!(app.mode(), Mode::Confirm);
    assert_eq!(press(&mut app, KeyCode::Esc), None);
    assert_eq!(app.mode(), Mode::Normal);
    assert_eq!(app.places.len(), 4);
}

#[test]
fn removing_the_last_place_leaves_an_empty_list() {
    let mut app = App::new(vec![places().remove(0)], Layout::Maximal);
    app.pane = Pane::Weather;
    app.apply(Action::Remove);
    press(&mut app, KeyCode::Char('y'));
    assert!(app.places.is_empty());
    assert!(app.selected_place().is_none());
    assert_eq!(app.pane, Pane::Places);
    assert_eq!(app.place_cursor, 0);
}

#[test]
fn removing_the_last_entry_moves_the_cursor_up() {
    let mut app = app();
    app.select_place(3);
    app.apply(Action::Remove);
    press(&mut app, KeyCode::Char('y'));
    assert_eq!(app.place_cursor, 2);
}

#[test]
fn a_move_does_nothing_while_a_filter_is_active() {
    let mut app = app();
    app.set_filter("e");
    select(&mut app, "Talheim");
    assert_eq!(app.apply(Action::MoveDown), None);
    assert_eq!(app.apply(Action::MoveUp), None);
    assert_eq!(file_order(&app), ["Talheim", "Leipzig", "Bergdorf", "-"]);
}

#[test]
fn the_rename_and_the_add_input_type_alt_letters_and_ctrl_u_clears_them() {
    let mut app = app();
    for action in [Action::Rename, Action::Add] {
        app.apply(action);
        app.input = TextField::default();
        type_in(&mut app, "ab");
        app.dialog_key(KeyEvent::new(KeyCode::Char('x'), KeyModifiers::ALT));
        assert_eq!(app.input.text(), "abx", "{action:?}");
        press(&mut app, KeyCode::Left);
        app.dialog_key(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::CONTROL));
        assert!(app.input.is_empty(), "{action:?}");
        press(&mut app, KeyCode::Esc);
    }
}
