//! The keys `a`, `R`, `d`, `e`, `D`, `t`, `:group` and `x` through the store, the questions
//! before a removal, the prompts with a bad text, and Ctrl-G in the draft of the notes.

use std::cell::RefCell;

use crossterm::event::{KeyEvent, KeyModifiers};
use jiff::civil::date;
use ratatui::{Terminal, backend::TestBackend};
use tuilibr::text_field::editor::{Edited, EditorError};

use super::{LineCommand, key, run_command, session};
use crate::{
    model::{Activity, Adventure, AdventureId, NoteKind, Status, TrackKind},
    paths::Paths,
    store::Shown,
    tui::{
        routes::app::{Mode, Overlay},
        session::{
            gear::tests::lend_in_place,
            routes::{KeyCode, Session},
        },
    },
};

/// Types `text` as single keys.
pub(super) fn type_text(session: &mut Session, text: &str) {
    for character in text.chars() {
        assert!(!session.on_event(&key(KeyCode::Char(character))));
    }
}

/// Types `text` and presses Enter.
pub(super) fn answer(session: &mut Session, text: &str) {
    type_text(session, text);
    assert!(!session.on_event(&key(KeyCode::Enter)));
}

/// The adventure `id` as the store gives it.
pub(super) fn stored(session: &Session, id: AdventureId) -> Option<Adventure> {
    session
        .store
        .adventures()
        .unwrap()
        .into_iter()
        .find(|adventure| adventure.id == id)
}

/// The text of the open prompt.
pub(super) fn prompt_text(session: &Session) -> String {
    match &session.app.overlay {
        Some(Overlay::Prompt(prompt)) => prompt.field.text().to_owned(),
        other => panic!("no prompt: {other:?}"),
    }
}

/// Clears the text of the prompt.
pub(super) fn clear_prompt(session: &mut Session) {
    let control_u = KeyEvent::new(KeyCode::Char('u'), KeyModifiers::CONTROL);
    session.on_event(&crossterm::event::Event::Key(control_u));
}

/// The session on "Ridge", the adventure with both tracks.
fn on_ridge(dir: &tempfile::TempDir) -> (Session, AdventureId) {
    let (mut session, _messages) = session(dir);
    type_text(&mut session, "j");
    let ridge = session.app.selected().unwrap().id;
    assert_eq!(session.app.selected().unwrap().name, "Ridge");
    (session, ridge)
}

#[tokio::test]
async fn a_adds_a_planned_adventure_and_selects_it() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = session(&dir);
    // In the details, `a` works only in the Links box.
    type_text(&mut session, "la");
    assert_eq!(session.app.mode(), Mode::Normal);
    type_text(&mut session, "ha");
    assert_eq!(session.app.mode(), Mode::Edit);
    assert!(session.takes_letters(), "the prompt keeps H and L");
    answer(&mut session, "Coast Walk");
    let selected = session.app.selected().unwrap().clone();
    assert_eq!(selected.name, "Coast Walk");
    assert_eq!(selected.status, Status::Planned);
    assert!(selected.tracks.is_empty());
    assert_eq!(session.app.pane, crate::tui::routes::app::Pane::Adventures);
    assert_eq!(session.app.status.text, "added \"Coast Walk\"");
    assert_eq!(session.store.adventures().unwrap().len(), 3);
}

#[tokio::test]
async fn an_empty_name_and_esc_add_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = session(&dir);
    type_text(&mut session, "a");
    answer(&mut session, "   ");
    assert_eq!(
        session.app.status.error.as_deref(),
        Some("the name is empty")
    );
    assert_eq!(prompt_text(&session), "   ");
    clear_prompt(&mut session);
    type_text(&mut session, "Coast");
    // The wheel over the list during the prompt keeps the selection.
    let area = ratatui::layout::Rect::new(0, 0, 30, 30);
    session.app.mouse.layout.screen = area;
    session.app.mouse.layout.adventures = area;
    let wheel = crossterm::event::MouseEvent {
        kind: crossterm::event::MouseEventKind::ScrollDown,
        column: 5,
        row: 5,
        modifiers: KeyModifiers::NONE,
    };
    session.on_event(&crossterm::event::Event::Mouse(wheel));
    assert_eq!(session.app.cursor, 0);
    session.on_event(&key(KeyCode::Esc));
    // Without the prompt, the same wheel moves the cursor.
    session.on_event(&crossterm::event::Event::Mouse(wheel));
    assert_eq!(session.app.cursor, 1);
    assert_eq!(session.store.adventures().unwrap().len(), 2);
}

#[tokio::test]
async fn capital_r_renames_and_keeps_the_cursor_on_the_adventure() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, ridge) = on_ridge(&dir);
    type_text(&mut session, "R");
    assert_eq!(prompt_text(&session), "Ridge");
    answer(&mut session, " East");
    assert_eq!(stored(&session, ridge).unwrap().name, "Ridge East");
    assert_eq!(session.app.selected().unwrap().id, ridge);
    assert_eq!(
        session.app.status.text,
        "renamed \"Ridge\" to \"Ridge East\""
    );
}

#[tokio::test]
async fn a_saved_edit_whose_reload_fails_says_saved() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, ridge) = on_ridge(&dir);
    // The rename never reads the parts, so only the reload after it fails.
    let database = Paths::below(dir.path()).database_file();
    let raw = rusqlite::Connection::open(&database).unwrap();
    raw.execute_batch("ALTER TABLE adventure_parts RENAME TO parts_gone")
        .unwrap();
    type_text(&mut session, "R");
    answer(&mut session, " East");
    let name: String = raw
        .query_row(
            "SELECT name FROM adventures WHERE id = ?1",
            [ridge.0],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(name, "Ridge East");
    let error = session.app.status.error.clone().unwrap();
    assert!(
        error.starts_with("Saved, but the list does not load:"),
        "{error}"
    );
    assert!(error.contains("adventure_parts"), "{error}");
}

#[tokio::test]
async fn d_sets_one_day_a_range_and_the_empty_text_removes_the_dates() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = session(&dir);
    let broken = session.app.selected().unwrap().id;
    type_text(&mut session, "d");
    assert_eq!(prompt_text(&session), "");
    answer(&mut session, "18.5.2026");
    let adventure = stored(&session, broken).unwrap();
    let may = date(2026, 5, 18);
    assert_eq!(
        (adventure.start_date, adventure.end_date),
        (Some(may), Some(may))
    );
    assert_eq!(session.app.status.text, "dates: 18 May 2026");
    type_text(&mut session, "d");
    assert_eq!(prompt_text(&session), "18.5.2026");
    answer(&mut session, "-20.5.2026");
    let adventure = stored(&session, broken).unwrap();
    assert_eq!(adventure.end_date, Some(date(2026, 5, 20)));
    type_text(&mut session, "d");
    clear_prompt(&mut session);
    answer(&mut session, "");
    let adventure = stored(&session, broken).unwrap();
    assert_eq!((adventure.start_date, adventure.end_date), (None, None));
    assert_eq!(session.app.status.text, "dates: no date");
}

#[tokio::test]
async fn d_with_two_ranges_stores_two_parts_and_one_range_removes_them() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = session(&dir);
    let broken = session.app.selected().unwrap().id;
    type_text(&mut session, "d");
    answer(&mut session, "20260516-20260517, 20260502-20260503");
    let adventure = stored(&session, broken).unwrap();
    let first = (date(2026, 5, 2), date(2026, 5, 3));
    let second = (date(2026, 5, 16), date(2026, 5, 17));
    assert_eq!(adventure.parts, vec![first, second]);
    assert_eq!(
        (adventure.start_date, adventure.end_date),
        (Some(first.0), Some(second.1))
    );
    assert_eq!(session.app.status.text, "dates: 2–3 May, 16–17 May 2026");
    type_text(&mut session, "d");
    assert_eq!(
        prompt_text(&session),
        "2.5.2026-3.5.2026, 16.5.2026-17.5.2026"
    );
    clear_prompt(&mut session);
    answer(&mut session, "2.5.2026-4.5.2026, 4.5.2026");
    let error = session.app.status.error.clone().unwrap();
    assert!(error.contains("overlap"), "{error}");
    assert_eq!(stored(&session, broken).unwrap().parts, vec![first, second]);
    // The prompt stays open with the typed ranges.
    assert_eq!(prompt_text(&session), "2.5.2026-4.5.2026, 4.5.2026");
    clear_prompt(&mut session);
    answer(&mut session, "2.5.2026-3.5.2026");
    let adventure = stored(&session, broken).unwrap();
    assert_eq!(adventure.parts, Vec::new());
    assert_eq!(
        (adventure.start_date, adventure.end_date),
        (Some(first.0), Some(first.1))
    );
}

#[tokio::test]
async fn d_with_a_bad_text_or_a_reversed_range_shows_the_error_and_writes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = session(&dir);
    let broken = session.app.selected().unwrap().id;
    type_text(&mut session, "d");
    answer(&mut session, "tomorrow at 9");
    let error = session.app.status.error.clone().unwrap();
    assert!(error.contains("is no date"), "{error}");
    assert_eq!(prompt_text(&session), "tomorrow at 9");
    clear_prompt(&mut session);
    answer(&mut session, "20.5.2026-18.5.2026");
    let error = session.app.status.error.clone().unwrap();
    assert!(error.contains("comes before"), "{error}");
    assert_eq!(stored(&session, broken).unwrap().start_date, None);
}

#[tokio::test]
async fn e_drafts_the_notes_and_x_y_removes_the_adventure() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, ridge) = on_ridge(&dir);
    type_text(&mut session, "e");
    type_text(&mut session, "Water");
    let alt_enter = KeyEvent::new(KeyCode::Enter, KeyModifiers::ALT);
    session.on_event(&crossterm::event::Event::Key(alt_enter));
    answer(&mut session, "at the hut");
    assert_eq!(stored(&session, ridge).unwrap().notes, "Water\nat the hut");
    assert_eq!(session.app.status.text, "notes saved");
}

#[tokio::test]
async fn notes_that_changed_outside_keep_the_draft_and_the_stored_text() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, ridge) = on_ridge(&dir);
    type_text(&mut session, "eDay 1");
    // `glisr route merge` in another terminal appends notes while the draft is open.
    session
        .store
        .set_notes(ridge, NoteKind::Before, "", "Water at the hut")
        .unwrap();
    session.on_event(&key(KeyCode::Enter));
    let error = session.app.status.error.clone().unwrap();
    assert!(error.contains("changed outside"), "{error}");
    // The prompt holds the new stored text, a blank line and the draft.
    assert_eq!(prompt_text(&session), "Water at the hut\n\nDay 1");
    assert_eq!(stored(&session, ridge).unwrap().notes, "Water at the hut");
    // The prompt now stands over the new stored text, so a second Enter writes both texts.
    session.on_event(&key(KeyCode::Enter));
    assert_eq!(
        stored(&session, ridge).unwrap().notes,
        "Water at the hut\n\nDay 1"
    );
    assert_eq!(session.app.overlay, None);
}

#[tokio::test]
async fn a_failed_write_over_unchanged_notes_keeps_only_the_draft() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, ridge) = on_ridge(&dir);
    session
        .store
        .set_notes(ridge, NoteKind::Before, "", "Water")
        .unwrap();
    session.reload_adventures();
    // A locked database, not another write: the stored text is still the start of the draft.
    session
        .app
        .notes_failed(ridge, NoteKind::Before, "Water", "Water at the hut");
    assert_eq!(prompt_text(&session), "Water at the hut");
}

#[tokio::test]
async fn the_notes_of_a_removed_adventure_keep_the_draft() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, ridge) = on_ridge(&dir);
    type_text(&mut session, "eDay 1");
    session.store.remove_adventure(ridge).unwrap();
    session.on_event(&key(KeyCode::Enter));
    let error = session.app.status.error.clone().unwrap();
    assert!(error.contains("changed outside glisr"), "{error}");
    assert_eq!(prompt_text(&session), "Day 1");
}

thread_local! {
    /// The texts and the line flags of the fake editor.
    static CALLS: RefCell<Vec<(String, bool)>> = const { RefCell::new(Vec::new()) };
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "the editor of the session returns a result"
)]
fn add_line(text: &str, multi_line: bool) -> Edited {
    CALLS.with(|calls| calls.borrow_mut().push((text.to_owned(), multi_line)));
    Ok(format!("{text}\nDay 2"))
}

/// The fake editor that fails.
fn fail(_text: &str, _multi_line: bool) -> Edited {
    Err(EditorError::NoEditor)
}

/// Ctrl-G, then the editor as the loop runs it.
fn run_editor(session: &mut Session, editor: fn(&str, bool) -> Edited) {
    session.edit_text = editor;
    let control_g = KeyEvent::new(KeyCode::Char('g'), KeyModifiers::CONTROL);
    assert!(!session.on_event(&crossterm::event::Event::Key(control_g)));
    assert!(session.take_editor_pending(), "Ctrl-G asks for the editor");
    assert!(!session.take_editor_pending(), "one time");
    let mut terminal = Terminal::new(TestBackend::new(80, 26)).unwrap();
    session.run_editor(&mut terminal, &mut lend_in_place);
}

#[tokio::test]
async fn ctrl_g_edits_the_draft_of_the_notes_and_a_failed_editor_keeps_the_text() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, ridge) = on_ridge(&dir);
    type_text(&mut session, "eDay 1");
    run_editor(&mut session, add_line);
    CALLS.with(|calls| assert_eq!(*calls.borrow(), [("Day 1".to_owned(), true)]));
    assert_eq!(prompt_text(&session), "Day 1\nDay 2");
    run_editor(&mut session, fail);
    assert_eq!(prompt_text(&session), "Day 1\nDay 2");
    assert!(session.app.status.error.is_some());
    session.on_event(&key(KeyCode::Enter));
    assert_eq!(stored(&session, ridge).unwrap().notes, "Day 1\nDay 2");
    // Without a text field, Ctrl-G asks for nothing.
    let control_g = KeyEvent::new(KeyCode::Char('g'), KeyModifiers::CONTROL);
    session.on_event(&crossterm::event::Event::Key(control_g));
    assert!(!session.take_editor_pending());
    let mut terminal = Terminal::new(TestBackend::new(80, 26)).unwrap();
    session.run_editor(&mut terminal, &mut lend_in_place);
}

#[tokio::test]
async fn ctrl_g_edits_the_filter_and_the_one_line_prompt() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = session(&dir);
    type_text(&mut session, "/");
    run_editor(&mut session, |_, _| Ok("ridge".to_owned()));
    assert_eq!(session.app.filter.text(), "ridge");
    assert_eq!(session.app.selected().unwrap().name, "Ridge");
    session.on_event(&key(KeyCode::Esc));
    type_text(&mut session, "R");
    run_editor(&mut session, |_, multi_line| {
        assert!(!multi_line);
        Ok("Ridge North".to_owned())
    });
    assert_eq!(prompt_text(&session), "Ridge North");
}

#[tokio::test]
async fn capital_d_toggles_planned_and_done() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, ridge) = on_ridge(&dir);
    type_text(&mut session, "D");
    assert_eq!(stored(&session, ridge).unwrap().status, Status::Planned);
    assert_eq!(
        session.app.selected().unwrap().id,
        ridge,
        "the cursor follows"
    );
    assert_eq!(session.app.status.text, "\"Ridge\" is planned");
    type_text(&mut session, "D");
    assert_eq!(stored(&session, ridge).unwrap().status, Status::Done);
}

#[tokio::test]
async fn t_cycles_the_activity_and_group_toggles_the_group_through_the_store() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, ridge) = on_ridge(&dir);
    let activity = |session: &Session| stored(session, ridge).unwrap().activity;
    assert_eq!(activity(&session), Activity::Hike);
    type_text(&mut session, "t");
    assert_eq!(activity(&session), Activity::Bike);
    assert_eq!(session.app.status.text, "\"Ridge\" is a bike trip");
    assert_eq!(session.app.selected().unwrap().activity, Activity::Bike);
    type_text(&mut session, "tt");
    assert_eq!(activity(&session), Activity::Hike);
    run_command(&mut session, LineCommand::Group);
    assert!(stored(&session, ridge).unwrap().group);
    assert_eq!(session.app.status.text, "\"Ridge\" is a group trip");
    run_command(&mut session, LineCommand::Group);
    assert!(!stored(&session, ridge).unwrap().group);
    assert_eq!(session.app.status.text, "\"Ridge\" is a solo trip");
    assert_eq!(session.app.selected().unwrap().id, ridge);
}

#[tokio::test]
async fn kind_swaps_the_kind_of_the_only_track_through_the_store() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, ridge) = on_ridge(&dir);
    run_command(&mut session, LineCommand::Kind);
    assert_eq!(
        session.app.status.error.as_deref(),
        Some("both tracks exist: :split one first")
    );
    session.edit(&crate::tui::routes::app::Edit::RemoveTrack(
        ridge,
        TrackKind::Tracked,
    ));
    let kinds = |session: &Session| -> Vec<TrackKind> {
        let adventure = stored(session, ridge).unwrap();
        adventure.tracks.iter().map(|track| track.kind).collect()
    };
    assert_eq!(kinds(&session), [TrackKind::Planned]);
    run_command(&mut session, LineCommand::Kind);
    assert_eq!(kinds(&session), [TrackKind::Tracked]);
    assert_eq!(session.app.status.text, "\"Ridge\" has a tracked track now");
    run_command(&mut session, LineCommand::Kind);
    assert_eq!(kinds(&session), [TrackKind::Planned]);
}

#[tokio::test]
async fn x_asks_and_y_removes_the_adventure_and_the_cursor_lands_on_a_neighbour() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = session(&dir);
    let broken = session.app.selected().unwrap().id;
    type_text(&mut session, "x");
    assert_eq!(session.app.mode(), Mode::Confirm);
    // Every other key keeps the question.
    type_text(&mut session, "j");
    assert_eq!(session.app.mode(), Mode::Confirm);
    session.on_event(&key(KeyCode::Esc));
    assert_eq!(session.app.overlay, None);
    assert!(
        stored(&session, broken).is_some(),
        "Esc keeps the adventure"
    );
    type_text(&mut session, "xy");
    assert_eq!(stored(&session, broken), None);
    assert_eq!(session.app.selected().unwrap().name, "Ridge");
    assert!(!session.app.shapes.contains_key(&broken));
    assert_eq!(session.app.status.text, "removed \"Broken\"");
    // The last adventure goes, and the list is empty.
    type_text(&mut session, "xy");
    assert!(session.app.adventures.is_empty());
    assert_eq!(session.app.selected(), None);
}

#[tokio::test]
async fn x_p_removes_only_the_planned_track() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, ridge) = on_ridge(&dir);
    session.app.map.shown = None;
    type_text(&mut session, "x");
    match &session.app.overlay {
        Some(Overlay::Question(question)) => {
            assert_eq!(
                question.text,
                "remove \"Ridge\" with its tracks, or one track"
            );
        }
        other => panic!("no question: {other:?}"),
    }
    type_text(&mut session, "p");
    let adventure = stored(&session, ridge).unwrap();
    assert_eq!(adventure.tracks.len(), 1);
    assert_eq!(adventure.tracks[0].kind, TrackKind::Tracked);
    assert_eq!(session.app.selected().unwrap().id, ridge);
    assert_eq!(
        session.app.status.text,
        "removed the planned track of \"Ridge\""
    );
    // Without the planned track, `p` is no answer, and the question stays.
    type_text(&mut session, "xp");
    assert!(session.app.overlay.is_some());
}

#[tokio::test]
async fn an_edit_that_the_store_refuses_shows_the_error_and_loads_the_list_again() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, ridge) = on_ridge(&dir);
    // Another process removes the adventure while the tab shows it.
    session.store.remove_adventure(ridge).unwrap();
    type_text(&mut session, "R");
    answer(&mut session, "x");
    let error = session.app.status.error.clone().unwrap();
    assert!(error.starts_with("The edit failed: "), "{error}");
    assert_eq!(session.app.adventures.len(), 1, "the list loads again");
}

#[tokio::test]
async fn x_refuses_a_new_adventure_with_the_reused_id_of_the_shown_one() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = session(&dir);
    let broken = session.app.selected().unwrap().id;
    assert_eq!(session.app.selected().unwrap().name, "Broken");
    // Another process removes "Broken", then adds an adventure with its id.
    session.store.remove_adventure(broken).unwrap();
    assert_eq!(session.store.add_adventure("Coast").unwrap(), broken);
    type_text(&mut session, "xy");
    let error = session.app.status.error.clone().unwrap();
    assert!(
        error.contains("the adventure Broken changed outside glisr"),
        "{error}"
    );
    assert_eq!(stored(&session, broken).unwrap().name, "Coast");
    let names: Vec<&str> = session
        .app
        .adventures
        .iter()
        .map(|adventure| adventure.name.as_str())
        .collect();
    assert!(names.contains(&"Coast"), "{names:?}");
    assert!(!names.contains(&"Broken"), "{names:?}");
}

#[tokio::test]
async fn a_second_enter_on_the_notes_of_a_removed_adventure_writes_into_no_new_adventure() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = session(&dir);
    let broken = session.app.selected().unwrap().id;
    type_text(&mut session, "eDay 1");
    session.store.remove_adventure(broken).unwrap();
    session.on_event(&key(KeyCode::Enter));
    assert_eq!(prompt_text(&session), "Day 1");
    // Another process adds an adventure with the id of "Broken", and its notes are empty too.
    assert_eq!(session.store.add_adventure("Coast").unwrap(), broken);
    session.on_event(&key(KeyCode::Enter));
    let error = session.app.status.error.clone().unwrap();
    assert!(error.contains("the adventure is gone"), "{error}");
    assert_eq!(stored(&session, broken).unwrap().notes, "");
}

#[tokio::test]
async fn zm_and_a_new_link_refuse_a_new_adventure_with_the_reused_id() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = session(&dir);
    let broken = session.app.selected().unwrap().id;
    session.store.remove_adventure(broken).unwrap();
    assert_eq!(session.store.add_adventure("Coast").unwrap(), broken);
    let layer = stored(&session, broken).unwrap().map_layer;
    type_text(&mut session, "zm");
    let error = session.app.status.error.clone().unwrap();
    assert!(error.contains("changed outside glisr"), "{error}");
    assert_eq!(stored(&session, broken).unwrap().map_layer, layer);
    let shown = Shown {
        id: broken,
        name: Some("Broken".to_owned()),
    };
    let error = session
        .store
        .add_adventure_link(shown, "Hut", "https://hut.example")
        .unwrap_err();
    assert!(
        error.to_string().contains("changed outside glisr"),
        "{error}"
    );
    assert!(stored(&session, broken).unwrap().links.is_empty());
}
