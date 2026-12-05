//! The split command `:split`: `p` or `t` picks the track, `y` returns the edit, and the cursor
//! goes to the new adventure after the store wrote it.

use super::*;
use crate::tui::routes::app::dialog::QuestionKind;

fn answer(app: &mut App, character: char) -> Option<Command> {
    app.dialog_key(&KeyEvent::from(KeyCode::Char(character)))
}

/// The app with the cursor on "Ridge Trail", which has both tracks.
fn on_ridge() -> App {
    let mut app = app();
    assert!(app.show(AdventureId(1)));
    app
}

/// `:split` and the answer of `kind`.
fn split(app: &mut App, kind: TrackKind) {
    assert_eq!(app.apply(Action::Split), None);
    let key = if kind == TrackKind::Planned { 'p' } else { 't' };
    assert_eq!(answer(app, key), None);
}

#[test]
fn split_asks_for_the_track_first_and_esc_cancels() {
    let mut app = on_ridge();
    assert_eq!(app.apply(Action::Split), None);
    let Some(Overlay::Question(question)) = &app.overlay else {
        panic!("no question: {:?}", app.overlay);
    };
    assert_eq!(question.kind, QuestionKind::SplitKind(AdventureId(1)));
    assert_eq!(
        question.view().answers,
        [('p', "planned"), ('t', "tracked")]
    );
    assert_eq!(app.dialog_key(&KeyEvent::from(KeyCode::Esc)), None);
    assert_eq!(app.overlay, None);
    // An adventure that went away asks nothing more.
    app.apply(Action::Split);
    app.adventures.clear();
    assert_eq!(answer(&mut app, 'p'), None);
    assert_eq!(app.overlay, None);
}

#[test]
fn an_adventure_with_one_track_refuses() {
    let mut app = app();
    assert!(app.show(AdventureId(3)));
    assert_eq!(app.apply(Action::Split), None);
    assert_eq!(app.overlay, None);
    assert_eq!(
        app.status.text,
        "\"Valley Walk\" has one track. A split needs a planned and a tracked track."
    );
}

#[test]
fn y_splits_the_picked_track_and_esc_keeps_it() {
    for kind in [TrackKind::Planned, TrackKind::Tracked] {
        let mut app = on_ridge();
        split(&mut app, kind);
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
        split(&mut app, kind);
        assert_eq!(answer(&mut app, 'y'), Some(Command::Edit(edit)));
    }
}

#[test]
fn after_the_split_the_cursor_goes_to_the_new_adventure() {
    let mut app = on_ridge();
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
