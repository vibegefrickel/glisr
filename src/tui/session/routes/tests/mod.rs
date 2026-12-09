//! The session of the Routes tab on a temporary store with the invented GPX fixtures.

mod areas;
mod detail_links;
mod edits;
mod forecast;
mod import;
mod links;
mod map;
mod merge;
mod planners;
mod pois;
mod shapes;
mod sheet;
mod split;

use crossterm::event::MouseEvent;

use std::{cell::RefCell, io, time::Duration};

use super::*;
use crate::{
    model::{AdventureTarget, KeepPlanned, MapLayer, TrackDraft, TrackSource},
    paths::Paths,
    tracks::{file, shape::Shapes, stats},
    tui::{
        command::Command as LineCommand,
        routes::app::{DetailBox, Mode, Pane},
        session::command::CommandTab,
    },
};
use edits::type_text;

const PLANNED: &str = include_str!("../../../../tracks/fixtures/planned.gpx");
const DAY_ONE: &str = include_str!("../../../../tracks/fixtures/tracked_day1.gpx");

/// A track draft of a fixture, with its stats.
fn draft(kind: TrackKind, gpx: &[u8]) -> TrackDraft {
    let segments = file::segments(&file::read(gpx).unwrap());
    TrackDraft {
        kind,
        source: TrackSource::Other,
        file_names: vec!["fixture.gpx".to_owned()],
        gpx: gpx.to_vec(),
        stats: stats::of_segments(&segments, kind == TrackKind::Tracked).unwrap(),
        days: Vec::new(),
        region: None,
        link: None,
    }
}

/// A store with one adventure that has both tracks of the fixtures, and a second adventure
/// whose planned file does not parse. The second adventure is the first entry of the list.
fn session(dir: &tempfile::TempDir) -> (Session, mpsc::UnboundedReceiver<Msg>) {
    let store = Store::open(Paths::below(dir.path()).database_file()).unwrap();
    let ridge = store
        .save_track(
            &AdventureTarget::New("Ridge".to_owned()),
            &draft(TrackKind::Planned, PLANNED.as_bytes()),
        )
        .unwrap();
    store
        .save_track(
            &AdventureTarget::Existing(ridge),
            &draft(TrackKind::Tracked, DAY_ONE.as_bytes()),
        )
        .unwrap();
    let mut broken = draft(TrackKind::Planned, PLANNED.as_bytes());
    broken.gpx = b"not a gpx file".to_vec();
    store
        .save_track(&AdventureTarget::New("Broken".to_owned()), &broken)
        .unwrap();
    let adventures = store.adventures().unwrap();
    let (tx, messages) = mpsc::unbounded_channel();
    let mut session = Session::new(
        &Config::default(),
        store,
        adventures,
        tx,
        (dir.path().join("tiles"), dir.path().join("sheets")),
    );
    // No test asks the BfN, Overpass or Open-Meteo. The tests of each fetch set the test server.
    session.area_sites = None;
    session.poi_site = None;
    session.forecast_site = None;
    (session, messages)
}

/// Makes each insert into `table` fail, as a full disk does.
fn refuse_inserts(dir: &tempfile::TempDir, table: &str) {
    rusqlite::Connection::open(Paths::below(dir.path()).database_file())
        .unwrap()
        .execute_batch(&format!(
            "CREATE TRIGGER refuse BEFORE INSERT ON {table} \
             BEGIN SELECT RAISE(ABORT, 'the disk is full'); END;"
        ))
        .unwrap();
}

/// Waits for the next message of a task and hands it to the session.
async fn settle(session: &mut Session, messages: &mut mpsc::UnboundedReceiver<Msg>) -> bool {
    let message = tokio::time::timeout(Duration::from_secs(20), messages.recv())
        .await
        .unwrap()
        .unwrap();
    session.on_message(message)
}

/// Hands the messages of the tasks to the session up to the first message that `last` accepts.
async fn settle_until(
    session: &mut Session,
    messages: &mut mpsc::UnboundedReceiver<Msg>,
    last: fn(&Msg) -> bool,
) {
    loop {
        let message = tokio::time::timeout(Duration::from_secs(20), messages.recv())
            .await
            .unwrap()
            .unwrap();
        let done = last(&message);
        session.on_message(message);
        if done {
            return;
        }
    }
}

/// Hands the messages of the tasks to the session up to the overlap of the question of `:merge`.
async fn overlap_read(session: &mut Session, messages: &mut mpsc::UnboundedReceiver<Msg>) {
    settle_until(session, messages, |message| {
        matches!(message, Msg::MergeOverlapRead { .. })
    })
    .await;
}

fn key(code: KeyCode) -> Event {
    Event::Key(KeyEvent::from(code))
}

#[tokio::test]
async fn the_keys_go_to_the_filter_the_help_and_the_app() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = session(&dir);
    assert!(!session.takes_letters());
    session.on_event(&key(KeyCode::Char('/')));
    assert!(session.takes_letters());
    session.on_event(&key(KeyCode::Char('q')));
    assert_eq!(session.app.filter.text(), "q");
    session.on_event(&key(KeyCode::Esc));
    session.on_event(&key(KeyCode::Char('?')));
    assert_eq!(session.app.mode(), Mode::Help);
    session.on_event(&key(KeyCode::Char('z')));
    assert_eq!(session.app.mode(), Mode::Normal);
    let mut release = KeyEvent::from(KeyCode::Char('j'));
    release.kind = KeyEventKind::Release;
    session.on_event(&Event::Key(release));
    assert_eq!(session.app.cursor, 0);
    session.on_event(&Event::FocusGained);
    session.on_event(&key(KeyCode::Char('g')));
    session.left_tab();
    session.on_event(&key(KeyCode::Char('G')));
    session.on_event(&key(KeyCode::Char('g')));
    assert_eq!(session.app.cursor, 1, "a reset drops the first g");
    assert!(
        !session.on_event(&key(KeyCode::Char('q'))),
        "q after g only drops the pair"
    );
    assert!(session.on_event(&key(KeyCode::Char('q'))));
    assert!(session.on_event(&Event::Key(KeyEvent::new(
        KeyCode::Char('c'),
        KeyModifiers::CONTROL
    ))));
}

#[tokio::test]
async fn a_click_reaches_the_app() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = session(&dir);
    session.app.mouse.layout.screen = ratatui::layout::Rect::new(0, 0, 80, 24);
    session.app.mouse.layout.details = ratatui::layout::Rect::new(40, 0, 40, 20);
    session.on_event(&Event::Mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: 50,
        row: 5,
        modifiers: KeyModifiers::NONE,
    }));
    assert_eq!(session.app.pane, Pane::Details);
}

#[tokio::test]
async fn a_drag_and_its_release_reach_the_app() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = session(&dir);
    session.app.mouse.layout.screen = ratatui::layout::Rect::new(0, 0, 80, 24);
    session.app.map_view.drag = Some(Position::new(50, 5));
    let mouse = |kind, column| {
        Event::Mouse(MouseEvent {
            kind,
            column,
            row: 5,
            modifiers: KeyModifiers::NONE,
        })
    };
    session.on_event(&mouse(MouseEventKind::Drag(MouseButton::Left), 52));
    assert_eq!(session.app.map_view.drag, Some(Position::new(52, 5)));
    session.on_event(&mouse(MouseEventKind::Up(MouseButton::Left), 52));
    assert_eq!(session.app.map_view.drag, None);
}

#[tokio::test]
async fn a_click_on_the_map_beside_a_dialog_closes_it_as_esc_does() {
    use crate::tui::routes::app::Drawn;
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = session(&dir);
    session.app.mouse.layout.screen = ratatui::layout::Rect::new(0, 0, 80, 24);
    session.app.map_view.drawn = Some(Drawn {
        frame: crate::map::tiles::MapFrame::around((0.5, 0.3), 8, 1.0, (400, 240)),
        fit_zoom: 8,
        origin: (40, 2),
        cells: (40, 12),
        visible: ratatui::layout::Rect::new(40, 2, 40, 12),
        margin: (10, 3),
    });
    // `R` opens the prompt of the name.
    press(&mut session, "R");
    assert!(session.app.in_dialog());
    let click = |column, row| {
        Event::Mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column,
            row,
            modifiers: KeyModifiers::NONE,
        })
    };
    // A click inside the box of a picker keeps the dialog, and a click beside the map too.
    session.app.mouse.layout.picker = Some(ratatui::layout::Rect::new(45, 3, 20, 6));
    session.on_event(&click(50, 5));
    session.on_event(&click(10, 5));
    assert!(session.app.in_dialog());
    session.on_event(&click(75, 12));
    assert!(!session.app.in_dialog());
}

/// Presses each character as one key.
fn press(session: &mut Session, characters: &str) {
    for character in characters.chars() {
        session.on_event(&key(KeyCode::Char(character)));
    }
}

/// A command of the tab without arguments, as `:merge`.
fn run_command(session: &mut Session, command: LineCommand) {
    session.tab_command(command, "");
}

/// `r` in the Protected areas box. The focus then goes back to where it was.
fn fetch_again(session: &mut Session) {
    let (pane, target, in_box) = (session.app.pane, session.app.detail_box, session.app.in_box);
    session.app.pane = Pane::Details;
    session.app.in_box = false;
    session.app.focus(DetailBox::Areas);
    session.on_event(&key(KeyCode::Char('r')));
    (session.app.pane, session.app.detail_box, session.app.in_box) = (pane, target, in_box);
}

/// `i` on the Packing list box: the picker of the packing list.
fn pick_list(session: &mut Session) {
    session.app.pane = Pane::Details;
    session.app.focus(DetailBox::PackingList);
    press(session, "i");
}

thread_local! {
    /// The URLs that `record_open` got, in place of a browser.
    static OPENED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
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

/// The URLs that the session opened since the last call.
fn opened() -> Vec<String> {
    OPENED.with(RefCell::take)
}

/// The session on "Ridge" with the recorder of the URLs.
fn on_ridge(dir: &tempfile::TempDir) -> (Session, AdventureId) {
    let (session, ridge, _messages) = listening_on_ridge(dir);
    (session, ridge)
}

/// The session on "Ridge" and the messages of its tasks.
fn listening_on_ridge(
    dir: &tempfile::TempDir,
) -> (Session, AdventureId, mpsc::UnboundedReceiver<Msg>) {
    let (mut session, messages) = session(dir);
    session.open_url = record_open;
    opened();
    type_text(&mut session, "j");
    let ridge = session.app.selected().unwrap().id;
    (session, ridge, messages)
}
