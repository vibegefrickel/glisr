//! The list of the adventures with transport, `a` with its picker, `gt` without and with trips,
//! and the adventure of a flow that drops when the user leaves it.

use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};

use super::*;

/// The names of the list, in its order.
fn listed(app: &App) -> Vec<&str> {
    (0..app.order.len())
        .map(|index| app.adventure_at(index).unwrap().name.as_str())
        .collect()
}

/// The app with home and without a stored trip: the list is empty.
fn bare_with_home() -> App {
    let mut app = bare_app();
    app.places = vec![home()];
    app
}

/// A trip of `direction` for the adventure `id`.
fn trip_of(id: i64, direction: Direction) -> Trip {
    Trip {
        adventure: AdventureId(id),
        ..ridge_trip(direction)
    }
}

/// Types `text` into the open picker.
fn type_in_picker(app: &mut App, text: &str) {
    for character in text.chars() {
        app.pick_key(&key(KeyCode::Char(character)));
    }
}

#[test]
fn the_list_shows_only_the_adventures_with_transport() {
    let mut app = bare_with_home();
    assert!(app.order.is_empty());
    assert_eq!(app.selected(), None);
    store_trip(&mut app, trip_of(4, Direction::Return));
    store_trip(&mut app, trip_of(3, Direction::Outbound));
    assert_eq!(listed(&app), ["Valley Walk", "Heath Day"]);
    assert_eq!(app.group_count(AdventureStatus::Planned), 1);
    assert_eq!(app.group_count(AdventureStatus::Done), 1);
}

#[test]
fn a_opens_the_picker_of_the_adventures_without_transport_in_the_two_groups() {
    let mut app = bare_with_home();
    store_trip(&mut app, trip_of(1, Direction::Outbound));
    assert_eq!(app.apply(Action::Add), None);
    assert_eq!(app.mode(), Mode::Pick);
    assert!(app.takes_letters());
    let picker = app.adventure_picker().unwrap();
    let choices = app.adventure_choices(picker);
    let labels: Vec<&str> = choices.iter().map(|choice| choice.label.as_str()).collect();
    assert_eq!(labels, ["Valley Walk", "Lake Loop", "Heath Day"]);
    assert_eq!(choices[0].detail, "14 Jun 2026");
    assert_eq!(choices[1].detail, "no date");
    assert_eq!(choices[2].pick, AdventureId(4));
    type_in_picker(&mut app, "lake");
    let picker = app.adventure_picker().unwrap();
    let labels: Vec<String> = app
        .adventure_choices(picker)
        .into_iter()
        .map(|choice| choice.label)
        .collect();
    assert_eq!(labels, ["Lake Loop"]);
    app.pick_key(&key(KeyCode::Down));
    app.pick_key(&key(KeyCode::Esc));
    assert_eq!(app.overlay, None);
    assert_eq!(listed(&app), ["Ridge Trail"]);
}

#[test]
fn a_without_an_adventure_without_transport_shows_a_message() {
    let mut empty = App::new(Vec::new(), Layout::Maximal, TimeZone::UTC);
    empty.apply(Action::Add);
    assert_eq!(empty.overlay, None);
    assert!(empty.status.text.contains("Add one in the Routes tab"));
    let mut full = app();
    full.apply(Action::Add);
    assert_eq!(full.overlay, None);
    assert_eq!(full.status.text, "Every adventure has transport.");
}

#[test]
fn enter_in_the_picker_starts_the_flow_and_esc_drops_the_adventure() {
    let mut app = bare_with_home();
    app.apply(Action::Add);
    type_in_picker(&mut app, "ridge");
    // A filter without a choice keeps the picker open on Enter.
    type_in_picker(&mut app, "x");
    assert_eq!(app.pick_key(&key(KeyCode::Enter)), None);
    assert!(app.adventure_picker().is_some());
    app.pick_key(&key(KeyCode::Backspace));
    assert_eq!(app.pick_key(&key(KeyCode::Enter)), None);
    assert_eq!(app.pending, Some(AdventureId(1)));
    assert_eq!(listed(&app), ["Ridge Trail"]);
    assert_eq!(app.selected().unwrap().id, AdventureId(1));
    assert_eq!(app.pane, Pane::Trips);
    assert_eq!(app.direction, Direction::Outbound);
    let Some(Overlay::Prompt(prompt)) = &app.overlay else {
        panic!("no prompt");
    };
    assert_eq!(prompt.kind, PromptKind::Time(Direction::Outbound));
    app.dialog_key(&key(KeyCode::Esc));
    assert_eq!(app.overlay, None);
    assert_eq!(app.pending, None);
    assert!(app.order.is_empty());
    // The empty list takes the focus, so its note does not show dimmed.
    assert_eq!(app.pane, Pane::Adventures);
}

#[test]
fn the_cursor_and_esc_leave_the_pending_adventure() {
    let mut app = bare_with_home();
    store_trip(&mut app, trip_of(4, Direction::Return));
    app.start_transport(AdventureId(1));
    // A bad time closes the prompt, and the adventure keeps the cursor.
    type_in(&mut app, "soon");
    app.dialog_key(&key(KeyCode::Enter));
    assert!(app.status.error.is_some());
    assert_eq!(listed(&app), ["Ridge Trail", "Heath Day"]);
    app.apply(Action::Left);
    app.apply(Action::Down);
    assert_eq!(app.pending, None);
    assert_eq!(listed(&app), ["Heath Day"]);
    assert_eq!(app.selected().unwrap().name, "Heath Day");
    app.start_transport(AdventureId(1));
    app.overlay = None;
    app.apply(Action::Back);
    assert_eq!(app.pane, Pane::Adventures);
    assert_eq!(listed(&app), ["Heath Day"]);
}

#[test]
fn a_click_on_another_entry_leaves_the_pending_adventure() {
    let mut app = bare_with_home();
    store_trip(&mut app, trip_of(4, Direction::Return));
    app.start_transport(AdventureId(1));
    app.overlay = None;
    app.layout.entries = vec![(0, Rect::new(0, 1, 20, 2)), (1, Rect::new(0, 3, 20, 2))];
    app.mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: 2,
        row: 3,
        modifiers: KeyModifiers::NONE,
    });
    assert_eq!(listed(&app), ["Heath Day"]);
    assert_eq!(app.selected().unwrap().name, "Heath Day");
}

#[test]
fn the_first_trip_keeps_the_adventure_and_the_removal_of_the_last_trip_drops_it() {
    let mut app = bare_with_home();
    store_trip(&mut app, trip_of(4, Direction::Return));
    app.start_transport(AdventureId(1));
    store_trip(&mut app, ridge_trip(Direction::Outbound));
    assert_eq!(app.pending, None);
    app.overlay = None;
    app.apply(Action::Left);
    app.apply(Action::Down);
    assert_eq!(listed(&app), ["Ridge Trail", "Heath Day"]);
    store_trip(&mut app, ridge_trip(Direction::Return));
    let only_outbound: Vec<Trip> = app
        .trips
        .iter()
        .filter(|trip| (trip.adventure, trip.direction) != (AdventureId(1), Direction::Return))
        .cloned()
        .collect();
    app.set_trips(only_outbound);
    assert_eq!(listed(&app), ["Ridge Trail", "Heath Day"]);
    let without_ridge: Vec<Trip> = app
        .trips
        .iter()
        .filter(|trip| trip.adventure != AdventureId(1))
        .cloned()
        .collect();
    app.set_trips(without_ridge);
    assert_eq!(listed(&app), ["Heath Day"]);
    assert_eq!(app.selected().unwrap().name, "Heath Day");
}

#[test]
fn a_running_search_and_its_picker_hold_the_adventure_after_a_tab_change() {
    let mut app = bare_with_home();
    app.start_transport(AdventureId(1));
    let Some(Command::Search(search)) = search(&mut app, "d 7:00") else {
        panic!("no search");
    };
    app.searching = Some((*search).clone());
    app.release_pending();
    assert_eq!(listed(&app), ["Ridge Trail"]);
    // Results under the help wait, and they hold the adventure too.
    app.overlay = Some(Overlay::Help);
    app.found(
        (*search).clone(),
        Ok(vec![found("2026-05-18T06:12:00Z", "2026-05-18T08:00:00Z")]),
    );
    assert!(app.ready.is_some());
    assert_eq!(listed(&app), ["Ridge Trail"]);
    app.overlay = None;
    app.open_ready();
    assert!(app.picker().is_some());
    app.pane = Pane::Trips;
    app.pick_key(&key(KeyCode::Esc));
    assert!(app.order.is_empty());
    assert_eq!(app.pane, Pane::Adventures);
    // A failed search drops an adventure that no flow holds.
    app.searching = Some((*search).clone());
    app.found(*search, Err("no network".to_owned()));
    assert!(app.order.is_empty());
    assert!(app.status.error.is_some());
}

#[test]
fn g_t_without_transport_starts_the_flow_and_with_transport_selects() {
    let mut bare = bare_with_home();
    bare.open_adventure(AdventureId(1));
    assert_eq!(bare.pending, Some(AdventureId(1)));
    assert!(matches!(bare.overlay, Some(Overlay::Prompt(_))));
    assert_eq!(listed(&bare), ["Ridge Trail"]);
    // Another adventure without transport closes the prompt of the first and starts its own.
    bare.open_adventure(AdventureId(2));
    assert_eq!(bare.pending, Some(AdventureId(2)));
    assert_eq!(listed(&bare), ["Lake Loop"]);
    assert_eq!(bare.overlay, None);
    assert!(bare.status.error.as_deref().unwrap().contains("no track"));
    let mut full = app();
    full.places = vec![home()];
    full.open_adventure(AdventureId(1));
    assert_eq!(full.pending, None);
    assert_eq!(full.overlay, None);
    assert_eq!(full.pane, Pane::Adventures);
    assert_eq!(full.selected().unwrap().id, AdventureId(1));
}
