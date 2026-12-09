//! The loop: the quit, the draws that an event or a new minute needs, the answers of the
//! terminal for the picture store, the messages and the terminal that Ctrl-G lends.

use super::*;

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
    assert!(changes_screen(&key(KeyCode::Char('j')), false));
    assert!(changes_screen(&mouse(MouseEventKind::ScrollUp), false));
    assert!(!changes_screen(&mouse(MouseEventKind::Moved), false));
    // Only the Routes tab acts on a left drag and its release.
    let left_drag = mouse(MouseEventKind::Drag(MouseButton::Left));
    assert!(changes_screen(&left_drag, true));
    assert!(!changes_screen(&left_drag, false));
    let left_release = mouse(MouseEventKind::Up(MouseButton::Left));
    assert!(changes_screen(&left_release, true));
    let right_drag = mouse(MouseEventKind::Drag(MouseButton::Right));
    assert!(!changes_screen(&right_drag, true));
    assert!(changes_screen(&Event::Resize(80, 26), false));
    assert!(changes_screen(&Event::FocusGained, false));
    assert!(!changes_screen(&Event::FocusLost, false));
    assert!(!changes_screen(&Event::Paste("text".to_owned()), false));
    let mut release = KeyEvent::new(KeyCode::Char('j'), KeyModifiers::NONE);
    release.kind = KeyEventKind::Release;
    assert!(!changes_screen(&Event::Key(release), false));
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
            &mut InPlace::default(),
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
            &mut InPlace::default(),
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
            &mut InPlace::default(),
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
            &mut InPlace::default(),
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
    let mut lend = InPlace::default();
    session
        .event_loop(&mut terminal, &mut events, &mut messages, &mut lend)
        .await
        .unwrap();
    assert_eq!(lend.lent, 1);
    assert_eq!(
        prompt_text(&session.gear),
        "Three days on the ridge.\nDay 2"
    );
}

/// A writer whose bytes the test reads after the terminal took it.
#[derive(Clone, Default)]
struct Shared(std::rc::Rc<std::cell::RefCell<Vec<u8>>>);

impl io::Write for Shared {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.borrow_mut().extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn a_crossterm_backend_gets_the_pictures_after_the_text() {
    let dir = tempfile::tempdir().unwrap();
    let start = Start::for_kitty(frame::CellSize {
        width: 8,
        height: 16,
    });
    let (mut session, _messages) = session_on(dir.path(), start);
    session.on_event(&shift('H'));
    let out = Shared::default();
    let backend = ratatui::backend::CrosstermBackend::new(out.clone());
    let viewport = ratatui::Viewport::Fixed(ratatui::layout::Rect::new(0, 0, 100, 30));
    let mut terminal =
        Terminal::with_options(backend, ratatui::TerminalOptions { viewport }).unwrap();
    session.draw_frame(&mut terminal).unwrap();
    let out = String::from_utf8_lossy(&out.0.borrow()).into_owned();
    // The Kitty graphics commands of the icons follow the text of the frame.
    let pictures = out.find("\u{1b}_G").unwrap();
    let text = out.find("Bavarian Forest").unwrap();
    assert!(text < pictures, "{out:?}");
}

#[tokio::test]
async fn the_draw_of_an_idle_routes_tab_asks_again_for_a_failed_forecast() {
    use std::time::Instant;

    use jiff::ToSpan;

    use crate::{
        http::server::{Reply, Server},
        meteo::route::Stamp,
        tui::routes::app::FETCH_PAUSE,
    };
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = session_with(&dir, &adventures());
    session.change_tab(Tab::Routes);
    let today = session.routes.app.today();
    let id = session.routes.app.selected().unwrap().id;
    let adventure = session
        .routes
        .app
        .adventures
        .iter_mut()
        .find(|adventure| adventure.id == id)
        .unwrap();
    adventure.start_date = Some(today.saturating_add(1.days()));
    adventure.end_date = Some(today.saturating_add(2.days()));
    let stamp = Stamp::of(adventure, today).unwrap();
    // A fetch failed one pause ago, and no event came since.
    let failed = Instant::now().checked_sub(FETCH_PAUSE).unwrap();
    let error = Err("no network".to_owned());
    session
        .routes
        .app
        .forecast_fetched(id, stamp, error, failed);
    let server = Server::start(vec![("/v1/forecast", Reply::status(500))]).await;
    session.routes.forecast_site = Some(server.base().to_owned());
    assert_eq!(session.routes.app.forecasts.loading, None);
    let mut terminal = Terminal::new(TestBackend::new(100, 30)).unwrap();
    session.draw_frame(&mut terminal).unwrap();
    assert_eq!(session.routes.app.forecasts.loading, Some(id));
}
