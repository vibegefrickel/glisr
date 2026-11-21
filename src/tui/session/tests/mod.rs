//! The session on plain events and the loop on a `TestBackend`. No test touches the terminal.
//! `editor.rs` holds the tests of Ctrl-G.

use std::sync::mpsc;

use crossterm::event::{KeyEvent, MouseEvent};
use ratatui::backend::TestBackend;
use tuilibr::pictures::kitty::answers::Answer;

mod editor;

use super::*;
use crate::tui::app::{Mode, Pane, tests::library};

fn session() -> (tempfile::TempDir, Session) {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("glisr.sqlite3")).unwrap();
    (
        dir,
        Session::new(&Config::default(), library(), store, Start::without_kitty()),
    )
}

/// The lend of the tests: the work runs at once, and no terminal changes.
#[expect(
    clippy::unnecessary_wraps,
    reason = "the lend of the session returns a result"
)]
fn lend_in_place<B: Backend>(
    _terminal: &mut Terminal<B>,
    work: &mut dyn FnMut() -> Edited,
) -> Result<Edited, LendError<Edited>> {
    Ok(work())
}

fn key(code: KeyCode) -> Event {
    Event::Key(KeyEvent::new(code, KeyModifiers::NONE))
}

fn mouse(kind: MouseEventKind) -> Event {
    Event::Mouse(MouseEvent {
        kind,
        column: 0,
        row: 0,
        modifiers: KeyModifiers::NONE,
    })
}

#[test]
fn q_and_ctrl_c_quit() {
    let (_dir, mut session) = session();
    assert_eq!(
        session.on_input(&key(KeyCode::Char('q'))),
        ControlFlow::Break(())
    );
    let control_c = Event::Key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL));
    assert_eq!(session.on_input(&control_c), ControlFlow::Break(()));
}

#[test]
fn a_key_moves_the_app_and_asks_for_a_draw() {
    let (_dir, mut session) = session();
    assert_eq!(
        session.on_input(&key(KeyCode::Char('j'))),
        ControlFlow::Continue(true)
    );
    assert_eq!(session.app.entry_cursor, 1);
    assert_eq!(
        session.on_input(&key(KeyCode::Char('z'))),
        ControlFlow::Continue(true)
    );
    let mut release = KeyEvent::new(KeyCode::Char('j'), KeyModifiers::NONE);
    release.kind = KeyEventKind::Release;
    assert_eq!(
        session.on_input(&Event::Key(release)),
        ControlFlow::Continue(false)
    );
    assert_eq!(session.app.entry_cursor, 1);
}

#[test]
fn the_filter_takes_the_letters_and_ctrl_c_still_quits() {
    let (_dir, mut session) = session();
    assert_eq!(
        session.on_input(&key(KeyCode::Char('/'))),
        ControlFlow::Continue(true)
    );
    assert_eq!(session.app.mode(), Mode::Filter);
    assert_eq!(
        session.on_input(&key(KeyCode::Char('q'))),
        ControlFlow::Continue(true)
    );
    assert_eq!(session.app.entry_filter.text(), "q");
    let control_c = Event::Key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL));
    assert_eq!(session.on_input(&control_c), ControlFlow::Break(()));
}

#[test]
fn a_key_clears_the_message() {
    let (_dir, mut session) = session();
    session.app.status.text = "a notice".to_owned();
    assert_eq!(
        session.on_input(&key(KeyCode::Char('k'))),
        ControlFlow::Continue(true)
    );
    assert!(session.app.status.text.is_empty());
}

#[test]
fn a_pointer_move_and_a_paste_need_no_draw() {
    let (_dir, mut session) = session();
    assert_eq!(
        session.on_input(&mouse(MouseEventKind::Moved)),
        ControlFlow::Continue(false)
    );
    assert_eq!(
        session.on_input(&Event::Paste("text".to_owned())),
        ControlFlow::Continue(false)
    );
    assert_eq!(
        session.on_input(&Event::Resize(80, 26)),
        ControlFlow::Continue(true)
    );
    assert_eq!(
        session.on_input(&mouse(MouseEventKind::ScrollDown)),
        ControlFlow::Continue(true),
        "the wheel outside the last layout does nothing but asks for a draw"
    );
}

#[test]
fn the_loop_draws_and_ends_with_q() {
    let (_dir, mut session) = session();
    let mut terminal = Terminal::new(TestBackend::new(80, 26)).unwrap();
    let (tx, rx) = mpsc::channel();
    for code in [KeyCode::Char('j'), KeyCode::Char('l'), KeyCode::Char('q')] {
        tx.send(Ok(key(code))).unwrap();
    }
    session
        .event_loop(&mut terminal, &rx, &mut lend_in_place)
        .unwrap();
    assert_eq!(session.app.pane, Pane::Content);
    let screen = frame::buffer::text(terminal.backend().buffer());
    assert!(screen.contains("Bavarian Forest"), "{screen}");
}

#[test]
fn terminal_answers_resize_and_focus_update_the_picture_store() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("glisr.sqlite3")).unwrap();
    let start = Start::for_kitty(frame::CellSize {
        width: 8,
        height: 16,
    });
    let mut session = Session::new(&Config::default(), library(), store, start);
    let mut terminal = Terminal::new(TestBackend::new(100, 30)).unwrap();
    session.draw_frame(&mut terminal).unwrap();
    let answer = Answer {
        id: 1,
        placement: Some(1),
        error: "ENOENT: image not found".to_owned(),
    };
    let read = Filtered {
        events: vec![Event::Resize(90, 28), Event::FocusGained],
        answers: vec![answer],
    };
    assert_eq!(session.on_filtered(read), ControlFlow::Continue(true));
    assert!(session.pictures.has_lost());
    session.draw_frame(&mut terminal).unwrap();
    let mut out = Vec::new();
    session.delete_pictures(&mut out).unwrap();
    assert!(!out.is_empty());
}

#[test]
fn the_loop_ends_when_the_reader_ends_and_fails_on_a_read_error() {
    let (_dir, mut session) = session();
    let mut terminal = Terminal::new(TestBackend::new(80, 26)).unwrap();
    let (tx, rx) = mpsc::channel();
    tx.send(Ok(key(KeyCode::Char('j')))).unwrap();
    drop(tx);
    session
        .event_loop(&mut terminal, &rx, &mut lend_in_place)
        .unwrap();
    let (tx, rx) = mpsc::channel();
    tx.send(Err(io::Error::other("the tty went away"))).unwrap();
    let error = session
        .event_loop(&mut terminal, &rx, &mut lend_in_place)
        .unwrap_err();
    assert!(
        format!("{error:#}").contains("read the terminal"),
        "{error:#}"
    );
}

#[test]
fn a_draw_follows_a_change_or_a_new_minute() {
    let start = SystemTime::UNIX_EPOCH + Duration::from_mins(1000);
    let clock = MinuteClock::drawn_at(start);
    assert!(needs_draw(true, &clock, start));
    assert!(!needs_draw(false, &clock, start));
    assert!(needs_draw(false, &clock, start + Duration::from_secs(61)));
}

thread_local! {
    /// The URLs that `record_open` got, in place of a browser.
    static OPENED: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Records the URL and opens nothing.
#[expect(
    clippy::unnecessary_wraps,
    reason = "the opener of the session returns a result"
)]
fn record_open(url: &str) -> io::Result<()> {
    OPENED.with(|opened| opened.borrow_mut().push(url.to_owned()));
    Ok(())
}

/// Fails as `open` fails without a browser.
fn fail_open(_url: &str) -> io::Result<()> {
    Err(io::Error::other("no browser"))
}

/// The session on the details of the first list, with one link under the cursor.
fn on_link(url: &str) -> (tempfile::TempDir, Session) {
    use crate::{
        model::{Link, LinkId},
        tui::app::{ContentLine, ListView, Selection},
    };
    let (dir, mut session) = session();
    let list = session.app.library.lists[0].id;
    session.app.library.lists[0].links.push(Link {
        id: LinkId(1),
        label: "Route".to_owned(),
        url: url.to_owned(),
        position: 0,
    });
    session.app.select(Selection::List(list));
    session.app.pane = Pane::Content;
    session.app.list_view = ListView::Details;
    session.app.select_line_of(ContentLine::Link(LinkId(1)));
    (dir, session)
}

#[test]
fn enter_on_a_link_opens_its_url() {
    let (_dir, mut session) = on_link("https://example.org/route");
    session.open_url = record_open;
    assert_eq!(
        session.on_input(&key(KeyCode::Enter)),
        ControlFlow::Continue(true)
    );
    OPENED.with(|opened| assert_eq!(*opened.borrow(), ["https://example.org/route"]));
    assert_eq!(session.app.status.text, "opened https://example.org/route");
}

#[test]
fn a_failed_open_and_a_url_without_a_web_scheme_show_an_error() {
    let (_dir, mut session) = on_link("https://example.org/route");
    session.open_url = fail_open;
    assert!(session.on_input(&key(KeyCode::Enter)).is_continue());
    let error = session.app.status.error.clone().unwrap();
    assert!(error.contains("no browser"), "{error}");
    let (_dir, mut session) = on_link("file:///etc/passwd");
    session.open_url = record_open;
    assert!(session.on_input(&key(KeyCode::Enter)).is_continue());
    let error = session.app.status.error.clone().unwrap();
    assert!(error.contains("https://"), "{error}");
    OPENED.with(|opened| assert!(opened.borrow().is_empty()));
}
