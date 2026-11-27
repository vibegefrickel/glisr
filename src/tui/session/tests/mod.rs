//! The shared session: the tabs, the loop on a `TestBackend` and the picture store. No test
//! touches the terminal or the network. The sessions of the tabs have their own tests.

mod links;

use std::{
    path::Path,
    time::{Duration, SystemTime},
};

use crossterm::event::MouseEvent;
use ratatui::{Terminal, backend::TestBackend};
use tuilibr::{pictures::kitty::answers::Answer, time::MinuteClock};

use super::{event_loop::needs_draw, *};
use crate::tui::{
    frame,
    gear::app::{Pane, tests::library},
    session::gear::tests::{
        editor::{add_line, control_g, prompt_text},
        lend_in_place,
    },
};

/// A session on a tempdir with the test library and no places, so no fetch starts.
fn session_on(dir: &Path, start: Start) -> (Session, mpsc::UnboundedReceiver<Msg>) {
    let paths = Paths::below(dir);
    let store = Store::open(paths.database_file()).unwrap();
    let (tx, messages) = mpsc::unbounded_channel();
    let data = (library(), Vec::new(), Vec::new());
    let session = Session::new(&Config::default(), paths, store, data, start, tx);
    (session, messages)
}

fn session() -> (tempfile::TempDir, Session) {
    let dir = tempfile::tempdir().unwrap();
    let (session, _messages) = session_on(dir.path(), Start::without_kitty());
    (dir, session)
}

fn key(code: KeyCode) -> Event {
    Event::Key(KeyEvent::new(code, KeyModifiers::NONE))
}

fn shift(character: char) -> Event {
    Event::Key(KeyEvent::new(KeyCode::Char(character), KeyModifiers::SHIFT))
}

fn click(column: u16, row: u16) -> Event {
    Event::Mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column,
        row,
        modifiers: KeyModifiers::NONE,
    })
}

fn mouse(kind: MouseEventKind) -> Event {
    Event::Mouse(MouseEvent {
        kind,
        column: 1,
        row: 1,
        modifiers: KeyModifiers::NONE,
    })
}

/// One read of the terminal with `events` and no answer.
fn read(events: Vec<Event>) -> Filtered {
    Filtered {
        events,
        answers: Vec::new(),
    }
}

/// The text of the screen after one draw of the current tab.
fn drawn(session: &mut Session) -> String {
    let mut terminal = Terminal::new(TestBackend::new(100, 30)).unwrap();
    session.draw_frame(&mut terminal).unwrap();
    frame::buffer::text(terminal.backend().buffer())
}

#[test]
fn glisr_starts_on_the_weather_tab_and_h_and_l_step_through_the_tabs() {
    let (_dir, mut session) = session();
    assert_eq!(session.bar.current, Tab::Weather);
    assert!(!session.on_event(&shift('L')));
    assert_eq!(session.bar.current, Tab::Routes);
    assert!(!session.on_event(&key(KeyCode::Char('L'))));
    assert_eq!(session.bar.current, Tab::Transport);
    session.on_event(&shift('L'));
    assert_eq!(session.bar.current, Tab::Gear);
    session.on_event(&shift('L'));
    assert_eq!(session.bar.current, Tab::Weather);
    session.on_event(&shift('H'));
    assert_eq!(session.bar.current, Tab::Gear);
}

#[test]
fn each_tab_keeps_its_selection() {
    let (_dir, mut session) = session();
    session.on_event(&shift('H'));
    session.on_event(&key(KeyCode::Char('j')));
    assert_eq!(session.gear.app.entry_cursor, 1);
    session.on_event(&shift('L'));
    session.on_event(&shift('H'));
    assert_eq!(session.bar.current, Tab::Gear);
    assert_eq!(session.gear.app.entry_cursor, 1);
}

#[test]
fn a_tab_change_drops_the_first_key_of_a_pair() {
    let (_dir, mut session) = session();
    session.on_event(&shift('H'));
    session.on_event(&key(KeyCode::Char('j')));
    session.on_event(&key(KeyCode::Char('j')));
    // `g L H g` is no `g g`, so the cursor stays. `d L H d` cuts no row the same way.
    session.on_event(&key(KeyCode::Char('g')));
    session.on_event(&shift('L'));
    session.on_event(&shift('H'));
    session.on_event(&key(KeyCode::Char('g')));
    assert_eq!(session.gear.app.entry_cursor, 2);
    session.on_event(&key(KeyCode::Char('g')));
    assert_eq!(session.gear.app.entry_cursor, 0);
}

#[test]
fn the_help_closes_on_any_key_and_keeps_the_tab() {
    let (_dir, mut session) = session();
    for tab in [Tab::Weather, Tab::Gear] {
        session.bar.current = tab;
        for closing in [key(KeyCode::Char('z')), shift('L'), key(KeyCode::Tab)] {
            session.on_event(&key(KeyCode::Char('?')));
            assert!(session.weather.app.waits_for_a_key() || session.gear.app.waits_for_a_key());
            session.on_event(&closing);
            assert!(!session.weather.app.waits_for_a_key());
            assert!(!session.gear.app.waits_for_a_key());
            assert_eq!(session.bar.current, tab);
        }
    }
}

#[test]
fn a_text_input_keeps_h_and_l() {
    let (_dir, mut session) = session();
    session.on_event(&key(KeyCode::Char('/')));
    session.on_event(&shift('L'));
    assert_eq!(session.bar.current, Tab::Weather);
    assert_eq!(session.weather.app.filter.text(), "L");
    session.on_event(&key(KeyCode::Esc));
    session.on_event(&shift('H'));
    session.on_event(&key(KeyCode::Char('/')));
    session.on_event(&shift('H'));
    assert_eq!(session.bar.current, Tab::Gear);
    assert_eq!(session.gear.app.entry_filter.text(), "H");
}

#[test]
fn ctrl_h_and_a_release_change_no_tab() {
    let (_dir, mut session) = session();
    session.on_event(&Event::Key(KeyEvent::new(
        KeyCode::Char('H'),
        KeyModifiers::CONTROL,
    )));
    let mut release = KeyEvent::new(KeyCode::Char('L'), KeyModifiers::SHIFT);
    release.kind = KeyEventKind::Release;
    session.on_event(&Event::Key(release));
    assert_eq!(session.bar.current, Tab::Weather);
}

#[test]
fn a_click_on_a_tab_selects_it() {
    let (_dir, mut session) = session();
    let screen = drawn(&mut session);
    assert!(
        screen.contains("Weather  Routes  Transport  Gear"),
        "{screen}"
    );
    assert_eq!(session.bar.areas.len(), 4);
    let gear = session.bar.areas[3];
    assert!(!session.on_event(&click(gear.x, gear.y)));
    assert_eq!(session.bar.current, Tab::Gear);
    let screen = drawn(&mut session);
    assert!(screen.contains("Bavarian Forest"), "{screen}");
    let routes = session.bar.areas[1];
    session.on_event(&click(routes.x + 1, routes.y));
    assert_eq!(session.bar.current, Tab::Routes);
    let screen = drawn(&mut session);
    assert!(screen.contains("No adventures yet."), "{screen}");
    let transport = session.bar.areas[2];
    session.on_event(&click(transport.x + 1, transport.y));
    let screen = drawn(&mut session);
    assert!(screen.contains("transitous.org/sources"), "{screen}");
}

#[test]
fn the_routes_tab_takes_its_keys_and_its_filter_keeps_h_and_l() {
    let (_dir, mut session) = session();
    session.on_event(&shift('L'));
    assert_eq!(session.bar.current, Tab::Routes);
    let text = drawn(&mut session);
    assert!(text.contains("Adventures"), "{text}");
    assert!(text.contains("No adventures yet."), "{text}");
    session.on_event(&key(KeyCode::Char('/')));
    session.on_event(&shift('L'));
    assert_eq!(session.bar.current, Tab::Routes);
    assert_eq!(session.routes.app.filter.text(), "L");
    session.on_event(&key(KeyCode::Esc));
    session.on_event(&key(KeyCode::Char('g')));
    session.on_event(&shift('L'));
    session.on_event(&shift('H'));
    assert!(session.on_event(&key(KeyCode::Char('q'))));
}

#[test]
fn the_transport_tab_takes_its_keys_and_quits_with_q() {
    let (_dir, mut session) = session();
    session.on_event(&shift('L'));
    session.on_event(&shift('L'));
    assert_eq!(session.bar.current, Tab::Transport);
    let screen = drawn(&mut session);
    assert!(screen.contains("No adventures yet."), "{screen}");
    assert!(!session.on_event(&key(KeyCode::Char('j'))));
    session.on_event(&key(KeyCode::Char('?')));
    session.on_event(&shift('L'));
    assert_eq!(session.bar.current, Tab::Transport);
    session.on_event(&key(KeyCode::Esc));
    assert!(!session.on_event(&mouse(MouseEventKind::ScrollDown)));
    let mut release = KeyEvent::new(KeyCode::Char('q'), KeyModifiers::NONE);
    release.kind = KeyEventKind::Release;
    assert!(!session.on_event(&Event::Key(release)));
    assert!(session.on_event(&key(KeyCode::Char('q'))));
    let control_c = Event::Key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL));
    assert!(session.on_event(&control_c));
}

#[test]
fn the_input_quits_or_asks_for_a_draw() {
    let (_dir, mut session) = session();
    let mut input = |event| session.on_filtered(read(vec![event]));
    assert_eq!(
        input(mouse(MouseEventKind::Moved)),
        ControlFlow::Continue(false)
    );
    assert_eq!(input(key(KeyCode::Char('j'))), ControlFlow::Continue(true));
    assert_eq!(input(Event::Resize(80, 26)), ControlFlow::Continue(true));
    assert_eq!(input(Event::FocusGained), ControlFlow::Continue(true));
    assert_eq!(input(key(KeyCode::Char('q'))), ControlFlow::Break(()));
}

#[test]
fn only_events_that_act_need_a_draw() {
    assert!(changes_screen(&key(KeyCode::Char('j'))));
    assert!(changes_screen(&mouse(MouseEventKind::ScrollUp)));
    assert!(!changes_screen(&mouse(MouseEventKind::Moved)));
    assert!(changes_screen(&Event::Resize(80, 26)));
    assert!(changes_screen(&Event::FocusGained));
    assert!(!changes_screen(&Event::FocusLost));
    assert!(!changes_screen(&Event::Paste("text".to_owned())));
    let mut release = KeyEvent::new(KeyCode::Char('j'), KeyModifiers::NONE);
    release.kind = KeyEventKind::Release;
    assert!(!changes_screen(&Event::Key(release)));
}

#[test]
fn a_draw_follows_a_change_or_a_new_minute() {
    let start = SystemTime::UNIX_EPOCH + Duration::from_mins(1000);
    let clock = MinuteClock::drawn_at(start);
    assert!(needs_draw(true, &clock, start));
    assert!(!needs_draw(false, &clock, start));
    assert!(needs_draw(false, &clock, start + Duration::from_secs(61)));
}

#[test]
fn terminal_answers_resize_and_focus_update_the_picture_store() {
    let dir = tempfile::tempdir().unwrap();
    let start = Start::for_kitty(frame::CellSize {
        width: 8,
        height: 16,
    });
    let (mut session, _messages) = session_on(dir.path(), start);
    session.on_event(&shift('H'));
    let mut terminal = Terminal::new(TestBackend::new(100, 30)).unwrap();
    session.draw_frame(&mut terminal).unwrap();
    let refused = Filtered {
        events: Vec::new(),
        answers: vec![Answer {
            id: 99,
            placement: Some(1),
            error: "EINVAL: bad placement".to_owned(),
        }],
    };
    assert_eq!(
        session.on_filtered(refused),
        ControlFlow::Continue(false),
        "a refusal is in the log only"
    );
    let lost = Filtered {
        events: vec![Event::Resize(90, 28), Event::FocusGained],
        answers: vec![Answer {
            id: 1,
            placement: Some(1),
            error: "ENOENT: image not found".to_owned(),
        }],
    };
    assert_eq!(session.on_filtered(lost), ControlFlow::Continue(true));
    assert!(session.pictures.has_lost());
    session.draw_frame(&mut terminal).unwrap();
    let mut out = Vec::new();
    session.delete_pictures(&mut out).unwrap();
    assert!(!out.is_empty());
}

#[tokio::test]
async fn the_loop_draws_and_ends_with_q() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages) = session_on(dir.path(), Start::without_kitty());
    let mut terminal = Terminal::new(TestBackend::new(80, 26)).unwrap();
    let (tx, mut events) = mpsc::unbounded_channel();
    for event in [
        shift('H'),
        key(KeyCode::Char('j')),
        key(KeyCode::Char('l')),
        key(KeyCode::Char('q')),
    ] {
        tx.send(Ok(event)).unwrap();
    }
    session
        .event_loop(
            &mut terminal,
            &mut events,
            &mut messages,
            &mut lend_in_place,
        )
        .await
        .unwrap();
    assert_eq!(session.gear.app.pane, Pane::Content);
    let screen = frame::buffer::text(terminal.backend().buffer());
    assert!(screen.contains("Bavarian Forest"), "{screen}");
}

#[tokio::test]
async fn the_loop_ends_when_the_reader_ends_and_fails_on_a_read_error() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages) = session_on(dir.path(), Start::without_kitty());
    let mut terminal = Terminal::new(TestBackend::new(80, 26)).unwrap();
    let (tx, mut events) = mpsc::unbounded_channel();
    tx.send(Ok(key(KeyCode::Char('j')))).unwrap();
    drop(tx);
    session
        .event_loop(
            &mut terminal,
            &mut events,
            &mut messages,
            &mut lend_in_place,
        )
        .await
        .unwrap();
    let (tx, mut events) = mpsc::unbounded_channel();
    tx.send(Err(io::Error::other("the tty went away"))).unwrap();
    let error = session
        .event_loop(
            &mut terminal,
            &mut events,
            &mut messages,
            &mut lend_in_place,
        )
        .await
        .unwrap_err();
    assert!(
        format!("{error:#}").contains("read the terminal"),
        "{error:#}"
    );
}

#[tokio::test]
async fn a_message_goes_to_the_weather_tab() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages) = session_on(dir.path(), Start::without_kitty());
    let mut terminal = Terminal::new(TestBackend::new(80, 26)).unwrap();
    let (tx, mut events) = mpsc::unbounded_channel();
    session.weather.app.fetching = true;
    let (messages_tx, mut extra) = mpsc::unbounded_channel();
    messages_tx.send(Msg::FetchEnded(0)).unwrap();
    assert!(session.drain_messages(extra.recv().await.unwrap(), &mut messages));
    assert!(!session.weather.app.fetching);
    tx.send(Ok(key(KeyCode::Char('q')))).unwrap();
    session
        .event_loop(
            &mut terminal,
            &mut events,
            &mut messages,
            &mut lend_in_place,
        )
        .await
        .unwrap();
}

#[tokio::test]
async fn the_loop_lends_the_terminal_after_ctrl_g() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages) = session_on(dir.path(), Start::without_kitty());
    session.on_event(&shift('H'));
    let list = session.gear.app.library.lists[0].id;
    session
        .gear
        .app
        .select(crate::tui::gear::app::Selection::List(list));
    session.gear.edit_text = add_line;
    let mut terminal = Terminal::new(TestBackend::new(80, 26)).unwrap();
    let (tx, mut events) = mpsc::unbounded_channel();
    for event in [key(KeyCode::Char('e')), control_g()] {
        tx.send(Ok(event)).unwrap();
    }
    drop(tx);
    let mut lent = 0;
    session
        .event_loop(
            &mut terminal,
            &mut events,
            &mut messages,
            &mut |terminal, work| {
                lent += 1;
                lend_in_place(terminal, work)
            },
        )
        .await
        .unwrap();
    assert_eq!(lent, 1);
    assert_eq!(
        prompt_text(&session.gear),
        "Three days on the ridge.\nDay 2"
    );
}
