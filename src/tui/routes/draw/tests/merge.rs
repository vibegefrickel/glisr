//! The merge in the list, the mode block and the message row.

use super::*;

fn last_row(terminal: &Terminal<TestBackend>) -> String {
    rows(terminal).pop().unwrap()
}

fn picking() -> App {
    let mut app = app();
    app.apply(Action::Merge);
    app
}

#[test]
fn the_pick_shows_the_mode_the_hint_and_the_mark() {
    let mut app = picking();
    let terminal = drawn(&mut app, 140, 30);
    let screen = screen(&terminal);
    assert!(screen.contains("MERGE"), "{screen}");
    assert!(
        last_row(&terminal).contains("merge \"Valley Walk\" into: j k pick · enter · esc cancels"),
        "{screen}"
    );
    assert!(screen.contains("» Valley Walk"), "{screen}");
    assert_eq!(screen.matches('»').count(), 1);
}

#[test]
fn the_mark_stays_where_the_cursor_moves() {
    let mut app = picking();
    app.apply(Action::Down);
    let screen = screen(&drawn(&mut app, 140, 30));
    assert!(screen.contains("» Valley Walk"), "{screen}");
    assert!(!screen.contains("» Lake Loop"), "{screen}");
}

#[test]
fn without_a_merge_no_mark_shows() {
    let screen = screen(&drawn(&mut app(), 140, 30));
    assert!(!screen.contains('»'), "{screen}");
    assert!(screen.contains("NORMAL"), "{screen}");
}

#[test]
fn the_question_with_one_answer() {
    let mut app = picking();
    app.apply(Action::Down);
    app.apply(Action::Enter);
    let terminal = drawn(&mut app, 140, 30);
    let row = last_row(&terminal);
    assert!(
        row.contains("Merge \"Valley Walk\" into \"Lake Loop\"? \"Valley Walk\" goes away."),
        "{row}"
    );
    assert!(row.contains("y merge"), "{row}");
    assert!(row.contains("esc keep"), "{row}");
    assert!(!row.contains("o keep"), "{row}");
    assert!(screen(&terminal).contains("MERGE"));
    app.set_merge_overlap(crate::tracks::merge::Overlaps {
        keep_into: Some(28),
        keep_from: None,
    });
    let row = last_row(&drawn(&mut app, 160, 30));
    assert!(
        row.contains("goes away. Within 200 m, the recording lies 28 % on the plan."),
        "{row}"
    );
}

#[test]
fn the_question_with_two_planned_tracks() {
    let mut app = picking();
    app.select(2);
    app.apply(Action::Enter);
    let row = last_row(&drawn(&mut app, 160, 30));
    assert!(
        row.contains("Merge \"Valley Walk\" into \"Ridge Trail\"?"),
        "{row}"
    );
    assert!(
        row.contains("y keep the planned track of \"Ridge Trail\""),
        "{row}"
    );
    assert!(row.contains("o keep the one of \"Valley Walk\""), "{row}");
    assert!(row.contains("esc cancel"), "{row}");
}

#[test]
fn an_error_shows_in_the_message_row_after_the_merge_ends() {
    let mut app = app();
    app.status.error = Some("The merge failed: no".to_owned());
    let row = last_row(&drawn(&mut app, 140, 30));
    assert!(row.contains("The merge failed: no"), "{row}");
}
