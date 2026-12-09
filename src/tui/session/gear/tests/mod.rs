//! The session of the Gear tab on plain events. No test touches the terminal. `editor.rs` holds
//! the tests of Ctrl-G. The tests of the loop are in the tests of the shared session.

use std::{io, ops::ControlFlow};

use crossterm::event::{KeyEvent, MouseEvent, MouseEventKind};
use ratatui::{
    Terminal,
    backend::{Backend, TestBackend},
};
use tuilibr::terminal::LendError;

pub(crate) mod editor;
mod sheet;

use super::*;
use crate::tui::{
    gear::app::{Mode, tests::library},
    session::{Lend, changes_screen},
};

pub(crate) fn session() -> (tempfile::TempDir, Session) {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("glisr.sqlite3")).unwrap();
    let sheets = dir.path().join("sheets");
    (
        dir,
        Session::new(&Config::default(), library(), store, sheets),
    )
}

impl Session {
    /// One event as the shared loop hands it over. `Break` quits. Else the flag tells whether
    /// the screen needs a draw.
    pub(crate) fn on_input(&mut self, event: &Event) -> ControlFlow<(), bool> {
        if self.on_event(event) {
            return ControlFlow::Break(());
        }
        ControlFlow::Continue(changes_screen(event, false))
    }
}

/// The lend of the tests: the work runs at once, and no terminal changes.
#[expect(
    clippy::unnecessary_wraps,
    reason = "the lend of the session returns a result"
)]
pub(crate) fn lend_in_place<B: Backend>(
    _terminal: &mut Terminal<B>,
    work: &mut dyn FnMut() -> Edited,
) -> Result<Edited, LendError<Edited>> {
    Ok(work())
}

/// The lend of the loop tests: the work runs at once, no terminal changes, and `lent` counts.
#[derive(Default)]
pub(crate) struct InPlace {
    pub(crate) lent: usize,
}

impl<B: Backend> Lend<B> for InPlace {
    fn lend<T>(
        &mut self,
        _terminal: &mut Terminal<B>,
        run: impl FnOnce() -> T,
    ) -> Result<T, LendError<T>> {
        self.lent += 1;
        Ok(run())
    }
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
        tui::gear::app::{ContentLine, ListView, Pane, Selection},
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

#[test]
fn a_failed_load_after_a_written_edit_says_that_the_edit_is_saved() {
    let (dir, mut session) = session();
    // The load reads the links of the lists, and the new list writes none.
    rusqlite::Connection::open(dir.path().join("glisr.sqlite3"))
        .unwrap()
        .execute_batch("DROP TABLE list_links;")
        .unwrap();
    let add = Edit::AddList("Winter".to_owned());
    assert!(!session.run(Some(Command::Edit(add))));
    let error = session.app.status.error.clone().unwrap();
    assert!(
        error.starts_with("Saved, but the list does not load: "),
        "{error}"
    );
    let added = rusqlite::Connection::open(dir.path().join("glisr.sqlite3"))
        .unwrap()
        .query_row(
            "SELECT COUNT(*) FROM lists WHERE name = 'Winter'",
            [],
            |row| row.get::<_, i64>(0),
        )
        .unwrap();
    assert_eq!(added, 1);
}
