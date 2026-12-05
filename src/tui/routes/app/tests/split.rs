//! The split command `:split`: the view of one track asks, `y` returns the edit, and the cursor goes to
//! the new adventure after the store wrote it.

use super::*;
use crate::tui::routes::app::dialog::QuestionKind;

fn answer(app: &mut App, character: char) -> Option<Command> {
    app.dialog_key(&KeyEvent::from(KeyCode::Char(character)))
}

/// The app with the cursor on "Ridge Trail", which has both tracks, in the view of `kind`.
fn on_ridge(kind: TrackKind) -> App {
    let mut app = app();
    assert!(app.show(AdventureId(1)));
    app.apply(Action::NextView);
    if kind == TrackKind::Tracked {
        app.apply(Action::NextView);
    }
    let view = match kind {
        TrackKind::Planned => View::Planned,
        TrackKind::Tracked => View::Tracked,
    };
    assert_eq!(app.view, view);
    app
}

#[test]
fn the_view_both_names_no_track() {
    let mut app = app();
    assert!(app.show(AdventureId(1)));
    assert_eq!(app.apply(Action::Split), None);
    assert_eq!(app.overlay, None);
    assert_eq!(
        app.status.text,
        "Pick the planned or the tracked view with Tab, then split."
    );
}

#[test]
fn an_adventure_with_one_track_refuses() {
    let mut app = app();
    assert!(app.show(AdventureId(3)));
    app.apply(Action::NextView);
    assert_eq!(app.apply(Action::Split), None);
    assert_eq!(app.overlay, None);
    assert_eq!(
        app.status.text,
        "\"Valley Walk\" has one track. A split needs a planned and a tracked track."
    );
}

#[test]
fn y_splits_the_track_of_the_view_and_esc_keeps_it() {
    for kind in [TrackKind::Planned, TrackKind::Tracked] {
        let mut app = on_ridge(kind);
        assert_eq!(app.apply(Action::Split), None);
        let edit = Edit::Split(AdventureId(1), kind);
        assert_eq!(
            app.overlay,
            Some(Overlay::Question(Question {
                text: format!(
                    "Move the {} track of \"Ridge Trail\" into a new adventure \"{}\"?",
                    kind.key(),
                    kind.key()
                ),
                kind: QuestionKind::Edit(edit.clone()),
            }))
        );
        let Some(Overlay::Question(question)) = &app.overlay else {
            panic!("no question");
        };
        assert_eq!(question.view().answers, &[('y', "split")]);
        // As at `x`, another key keeps the question, and Esc keeps the adventure.
        assert_eq!(answer(&mut app, 'n'), None);
        assert!(app.overlay.is_some());
        assert_eq!(app.dialog_key(&KeyEvent::from(KeyCode::Esc)), None);
        assert_eq!(app.overlay, None);
        app.apply(Action::Split);
        assert_eq!(answer(&mut app, 'y'), Some(Command::Edit(edit)));
    }
}

#[test]
fn after_the_split_the_cursor_goes_to_the_new_adventure() {
    let mut app = on_ridge(TrackKind::Tracked);
    let mut adventures = app.adventures.clone();
    let mut tracked = adventures[0].clone();
    adventures[0]
        .tracks
        .retain(|track| track.kind == TrackKind::Planned);
    adventures[0].status = Status::Planned;
    tracked.id = AdventureId(5);
    tracked.name = "tracked".to_owned();
    tracked
        .tracks
        .retain(|track| track.kind == TrackKind::Tracked);
    adventures.push(tracked);
    app.shapes.insert(AdventureId(5), Shapes::default());
    app.edited(
        adventures,
        &Edit::Split(AdventureId(1), TrackKind::Tracked),
        Some(AdventureId(5)),
    );
    assert_eq!(app.selected().unwrap().id, AdventureId(5));
    assert!(!app.shapes.contains_key(&AdventureId(1)));
    assert!(!app.shapes.contains_key(&AdventureId(5)));
    assert_eq!(
        app.status.text,
        "moved the tracked track of \"Ridge Trail\" into \"tracked\""
    );
}
