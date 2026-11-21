//! Ctrl-G in a text field: the editor gets the text of the field with the focus, and its result
//! goes back into that field. No test starts an editor or touches the terminal.

use std::cell::RefCell;

use tuilibr::text_field::editor::EditorError;

use super::*;
use crate::{
    model::CategoryId,
    tui::app::{ContentLine, Overlay, Selection},
};

thread_local! {
    /// The text and the line flag of each call of the fake editor.
    static CALLS: RefCell<Vec<(String, bool)>> = const { RefCell::new(Vec::new()) };
}

/// The fake editor: it adds a second line to the text.
#[expect(
    clippy::unnecessary_wraps,
    reason = "the editor of the session returns a result"
)]
fn add_line(text: &str, multi_line: bool) -> Edited {
    CALLS.with(|calls| calls.borrow_mut().push((text.to_owned(), multi_line)));
    Ok(format!("{text}\nDay 2"))
}

/// The fake editor that writes `tarp`, for the filters.
#[expect(
    clippy::unnecessary_wraps,
    reason = "the editor of the session returns a result"
)]
fn tarp(_text: &str, _multi_line: bool) -> Edited {
    Ok("tarp".to_owned())
}

/// The fake editor that writes a weight with a unit.
#[expect(
    clippy::unnecessary_wraps,
    reason = "the editor of the session returns a result"
)]
fn weight(_text: &str, _multi_line: bool) -> Edited {
    Ok("1 234 g".to_owned())
}

/// The fake editor that fails.
fn fail(_text: &str, _multi_line: bool) -> Edited {
    Err(EditorError::NoEditor)
}

/// One key without a modifier. No key of these tests quits.
fn press(session: &mut Session, code: KeyCode) {
    assert!(session.on_input(&key(code)).is_continue());
}

fn control_g() -> Event {
    Event::Key(KeyEvent::new(KeyCode::Char('g'), KeyModifiers::CONTROL))
}

/// Ctrl-G, then the editor as the loop runs it.
fn edit(session: &mut Session, editor: fn(&str, bool) -> Edited) {
    session.edit_text = editor;
    assert!(session.on_input(&control_g()).is_continue());
    assert!(session.editor_pending, "Ctrl-G asks for the editor");
    session.editor_pending = false;
    let mut terminal = Terminal::new(TestBackend::new(80, 26)).unwrap();
    session.run_editor(&mut terminal, &mut lend_in_place);
}

/// The session with the cursor of the left pane on the first list.
fn on_list() -> (tempfile::TempDir, Session) {
    let (dir, mut session) = session();
    let list = session.app.library.lists[0].id;
    session.app.select(Selection::List(list));
    (dir, session)
}

/// The text of the open prompt.
fn prompt_text(session: &Session) -> String {
    match &session.app.overlay {
        Some(Overlay::Prompt(prompt)) => prompt.field.text().to_owned(),
        other => panic!("no prompt: {other:?}"),
    }
}

#[test]
fn ctrl_g_edits_the_description_with_its_line_breaks() {
    let (_dir, mut session) = on_list();
    press(&mut session, KeyCode::Char('e'));
    edit(&mut session, add_line);
    CALLS.with(|calls| {
        assert_eq!(
            *calls.borrow(),
            [("Three days on the ridge.".to_owned(), true)]
        );
    });
    assert_eq!(prompt_text(&session), "Three days on the ridge.\nDay 2");
    assert_eq!(session.app.mode(), Mode::Edit, "the draft stays open");
}

#[test]
fn ctrl_g_edits_a_name_in_one_line() {
    let (_dir, mut session) = on_list();
    press(&mut session, KeyCode::Char('R'));
    edit(&mut session, add_line);
    CALLS.with(|calls| assert!(!calls.borrow()[0].1, "a name has one line"));
}

#[test]
fn ctrl_g_edits_the_filter_and_puts_the_cursor_on_the_first_match() {
    let (_dir, mut session) = on_list();
    session.app.pane = Pane::Content;
    press(&mut session, KeyCode::Char('/'));
    edit(&mut session, tarp);
    assert_eq!(session.app.filter().text(), "tarp");
    assert_eq!(
        session.app.content_line(),
        Some(ContentLine::Category(CategoryId(11)))
    );
    assert_eq!(
        session
            .app
            .content_lines()
            .iter()
            .filter(|line| matches!(line, ContentLine::Row(..)))
            .count(),
        1,
        "only the tarp matches"
    );
}

#[test]
fn ctrl_g_edits_the_filter_of_a_picker() {
    let (_dir, mut session) = on_list();
    session.app.pane = Pane::Content;
    press(&mut session, KeyCode::Char('a'));
    edit(&mut session, tarp);
    let Some(Overlay::Picker(picker)) = &session.app.overlay else {
        panic!("no picker");
    };
    assert_eq!((picker.filter.text(), picker.cursor), ("tarp", 0));
}

#[test]
fn ctrl_g_in_the_weight_of_the_form_keeps_the_digits() {
    let (_dir, mut session) = on_list();
    session.app.pane = Pane::Content;
    // The cursor stands on the first heading. `j` goes to the tarp, `e` opens its form.
    press(&mut session, KeyCode::Char('j'));
    press(&mut session, KeyCode::Char('e'));
    press(&mut session, KeyCode::Tab);
    press(&mut session, KeyCode::Tab);
    edit(&mut session, weight);
    let Some(Overlay::Form(form)) = &session.app.overlay else {
        panic!("no form");
    };
    assert_eq!(form.weight.text(), "1234");
}

#[test]
fn ctrl_g_outside_a_text_field_does_nothing() {
    let (_dir, mut session) = on_list();
    assert!(session.on_input(&control_g()).is_continue());
    assert!(!session.editor_pending);
}

#[test]
fn a_failed_editor_keeps_the_text_and_shows_the_error() {
    let (_dir, mut session) = on_list();
    press(&mut session, KeyCode::Char('e'));
    edit(&mut session, fail);
    assert_eq!(prompt_text(&session), "Three days on the ridge.");
    let error = session.app.status.error.clone().unwrap();
    assert!(error.contains("no editor found"), "{error}");
}

#[test]
fn a_failed_take_back_keeps_the_edited_text_and_shows_the_error() {
    let (_dir, mut session) = on_list();
    press(&mut session, KeyCode::Char('e'));
    session.edit_text = add_line;
    let mut terminal = Terminal::new(TestBackend::new(80, 26)).unwrap();
    session.run_editor(&mut terminal, &mut |_terminal, work| {
        Err(LendError {
            error: io::Error::other("no tty"),
            value: Some(work()),
        })
    });
    assert_eq!(prompt_text(&session), "Three days on the ridge.\nDay 2");
    let error = session.app.status.error.clone().unwrap();
    assert!(error.contains("no tty"), "{error}");
}

#[test]
fn the_loop_lends_the_terminal_after_ctrl_g() {
    let (_dir, mut session) = on_list();
    session.edit_text = add_line;
    let mut terminal = Terminal::new(TestBackend::new(80, 26)).unwrap();
    let (tx, rx) = mpsc::channel();
    for event in [key(KeyCode::Char('e')), control_g()] {
        tx.send(Ok(event)).unwrap();
    }
    drop(tx);
    let mut lent = 0;
    session
        .event_loop(&mut terminal, &rx, &mut |terminal, work| {
            lent += 1;
            lend_in_place(terminal, work)
        })
        .unwrap();
    assert_eq!(lent, 1);
    assert_eq!(prompt_text(&session), "Three days on the ridge.\nDay 2");
}

#[test]
fn a_failed_release_starts_no_editor_and_shows_the_error() {
    let (_dir, mut session) = on_list();
    press(&mut session, KeyCode::Char('e'));
    session.edit_text = add_line;
    let mut terminal = Terminal::new(TestBackend::new(80, 26)).unwrap();
    session.run_editor(&mut terminal, &mut |_terminal, _work| {
        Err(LendError {
            error: io::Error::other("raw mode"),
            value: None,
        })
    });
    assert_eq!(prompt_text(&session), "Three days on the ridge.");
    let error = session.app.status.error.clone().unwrap();
    assert!(error.contains("raw mode"), "{error}");
}

#[test]
fn the_editor_needs_a_text_field_also_when_the_loop_asks() {
    let (_dir, mut session) = on_list();
    let mut terminal = Terminal::new(TestBackend::new(80, 26)).unwrap();
    let mut lent = false;
    session.run_editor(&mut terminal, &mut |terminal, work| {
        lent = true;
        lend_in_place(terminal, work)
    });
    assert!(!lent);
}
