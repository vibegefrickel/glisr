//! The merge key: the pick, the question, the answers and the cancel at each step.

use crossterm::event::KeyModifiers;

use super::*;
use crate::tracks::merge::Overlaps;

fn press(app: &mut App, character: char) -> Option<Command> {
    app.merge_key(&KeyEvent::from(KeyCode::Char(character)))
}

/// The cursor is on "Valley Walk" (planned track), and `:merge` starts the pick.
fn picking() -> App {
    let mut app = app();
    app.apply(Action::Merge);
    app
}

#[test]
fn merge_starts_the_pick_for_the_selected_adventure() {
    let app = picking();
    assert_eq!(app.overlay, Some(Overlay::Merge(AdventureId(3))));
    assert_eq!(app.mode(), Mode::Merge);
    assert_eq!(app.mode().name(), "MERGE");
    assert_eq!(app.merge_from(), Some(AdventureId(3)));
    assert!(app.merging());
    assert!(!app.merge_asks());
}

#[test]
fn merge_does_nothing_without_an_adventure_and_starts_from_inside_a_box() {
    let mut app = app();
    app.set_filter("no such adventure");
    app.apply(Action::Merge);
    assert_eq!(app.overlay, None);
    app.set_filter("");
    inside(&mut app, DetailBox::Links);
    let selected = app.selected().unwrap().id;
    app.apply(Action::Merge);
    assert_eq!(app.overlay, Some(Overlay::Merge(selected)));
    assert_eq!(app.pane, Pane::Adventures, "the pick moves in the list");
}

#[test]
fn the_cursor_moves_during_the_pick_and_the_other_keys_do_nothing() {
    let mut app = picking();
    app.apply(Action::Down);
    assert_eq!(app.cursor, 1);
    app.apply(Action::Last);
    assert_eq!(app.cursor, 3);
    app.apply(Action::First);
    for action in [
        Action::Filter,
        Action::Help,
        Action::Right,
        Action::Left,
        Action::Merge,
        Action::NextView,
        Action::ToggleList,
    ] {
        assert_eq!(app.apply(action), None);
    }
    assert_eq!(app.overlay, Some(Overlay::Merge(AdventureId(3))));
    assert_eq!(app.pane, Pane::Adventures);
    assert_eq!(app.apply(Action::Quit), Some(Command::Quit));
}

#[test]
fn esc_cancels_the_pick() {
    let mut app = picking();
    app.apply(Action::Down);
    assert_eq!(app.apply(Action::Back), None);
    assert_eq!(app.overlay, None);
    assert_eq!(app.adventures.len(), 4);
}

#[test]
fn enter_on_the_adventure_itself_does_nothing() {
    let mut app = picking();
    app.apply(Action::Enter);
    assert_eq!(app.overlay, Some(Overlay::Merge(AdventureId(3))));
}

#[test]
fn enter_on_another_adventure_asks_with_one_answer() {
    let mut app = picking();
    app.apply(Action::Down);
    assert_eq!(
        app.apply(Action::Enter),
        Some(Command::MergeOverlap {
            from: AdventureId(3),
            into: AdventureId(2),
        })
    );
    let mut ask = MergeAsk {
        from: AdventureId(3),
        into: AdventureId(2),
        both_planned: false,
        overlap: Overlaps::default(),
    };
    assert_eq!(app.overlay, Some(Overlay::MergeAsk(ask)));
    let shares = Overlaps {
        keep_into: Some(28),
        keep_from: None,
    };
    app.set_merge_overlap(shares);
    ask.overlap = shares;
    assert_eq!(app.overlay, Some(Overlay::MergeAsk(ask)));
    assert!(app.merge_asks());
    assert_eq!(app.merge_from(), Some(AdventureId(3)));
    // `o` has no meaning without two planned tracks.
    assert_eq!(press(&mut app, 'o'), None);
    assert_eq!(press(&mut app, 'x'), None);
    assert_eq!(app.overlay, Some(Overlay::MergeAsk(ask)));
    assert_eq!(
        press(&mut app, 'y'),
        Some(Command::Merge {
            from: AdventureId(3),
            into: AdventureId(2),
            keep: KeepPlanned::Into,
        })
    );
    assert_eq!(app.overlay, None);
}

#[test]
fn enter_on_an_adventure_with_a_planned_track_asks_with_two_answers() {
    let mut app = picking();
    app.select(2);
    app.apply(Action::Enter);
    let Some(Overlay::MergeAsk(ask)) = app.overlay else {
        panic!("no question");
    };
    assert!(ask.both_planned);
    assert_eq!(
        press(&mut app, 'o'),
        Some(Command::Merge {
            from: AdventureId(3),
            into: AdventureId(1),
            keep: KeepPlanned::From,
        })
    );
    assert_eq!(app.overlay, None);
}

#[test]
fn y_keeps_the_planned_track_of_the_adventure_that_stays() {
    let mut app = picking();
    app.select(2);
    app.apply(Action::Enter);
    let command = press(&mut app, 'y');
    assert_eq!(
        command,
        Some(Command::Merge {
            from: AdventureId(3),
            into: AdventureId(1),
            keep: KeepPlanned::Into,
        })
    );
}

#[test]
fn esc_cancels_the_question_and_changes_nothing() {
    let mut app = picking();
    app.select(2);
    app.apply(Action::Enter);
    let key = KeyEvent::from(KeyCode::Esc);
    assert_eq!(app.merge_key(&key), None);
    assert_eq!(app.overlay, None);
    assert_eq!(app.cursor, 2);
    assert_eq!(app.adventures.len(), 4);
}

#[test]
fn a_control_key_and_a_stray_call_pick_nothing() {
    let mut app = picking();
    app.select(1);
    app.apply(Action::Enter);
    let key = KeyEvent::new(KeyCode::Char('y'), KeyModifiers::CONTROL);
    assert_eq!(app.merge_key(&key), None);
    assert!(app.merge_asks());
    app.overlay = None;
    assert_eq!(press(&mut app, 'y'), None);
}

#[test]
fn a_merge_puts_the_cursor_on_the_adventure_that_stays() {
    let mut app = picking();
    let mut remaining = adventures();
    remaining.retain(|adventure| adventure.id != AdventureId(3));
    app.shapes.insert(AdventureId(3), Shapes::default());
    app.merged(remaining, AdventureId(3), AdventureId(1));
    assert_eq!(app.overlay, None);
    assert_eq!(app.selected().unwrap().id, AdventureId(1));
    assert!(!app.shapes.contains_key(&AdventureId(1)));
    assert!(!app.shapes.contains_key(&AdventureId(3)));
    assert!(app.stale.is_empty());
}

#[test]
fn a_filter_that_hides_the_adventure_that_stays_clears() {
    let mut app = app();
    app.set_filter("heath");
    let mut remaining = adventures();
    remaining.retain(|adventure| adventure.id != AdventureId(3));
    app.merged(remaining, AdventureId(3), AdventureId(2));
    assert!(app.filter.is_empty());
    assert_eq!(app.selected().unwrap().id, AdventureId(2));
}

#[test]
fn a_task_that_loads_a_merged_adventure_becomes_stale() {
    let mut app = app();
    app.loading.insert(AdventureId(1));
    app.drop_shapes(AdventureId(1));
    app.drop_shapes(AdventureId(2));
    assert!(app.stale.contains(&AdventureId(1)));
    assert!(!app.stale.contains(&AdventureId(2)));
}

#[test]
fn enter_in_the_pick_without_a_selected_adventure_asks_nothing() {
    let mut app = picking();
    app.set_filter("no such adventure");
    assert!(app.selected().is_none());
    assert_eq!(app.apply(Action::Enter), None);
    assert_eq!(app.overlay, Some(Overlay::Merge(AdventureId(3))));
    assert!(!app.merge_asks());
}
