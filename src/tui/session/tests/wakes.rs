//! The wakes of the loop without a new event: a held key after the wait of the answers, a
//! message of a task, a burst of messages, the editor of Ctrl-G and the file picker of `:import` in
//! the Routes tab.

use image::RgbImage;
use ratatui::backend::Backend;
use tuilibr::pictures::shape::copies::Bitmap;

use super::*;
use crate::{
    map::{MapPicture, MapSpec, tiles::MapFrame},
    model::MapLayer,
    tui::session::{event_loop::PictureOutput, routes::FilePicker},
};

/// Runs the loop on `events` until the reader ends, and gives the terminal.
async fn run(
    session: &mut Session,
    events: &mut mpsc::UnboundedReceiver<io::Result<Event>>,
    messages: &mut mpsc::UnboundedReceiver<Msg>,
) -> Terminal<TestBackend> {
    let mut terminal = Terminal::new(TestBackend::new(80, 26)).unwrap();
    session
        .event_loop(&mut terminal, events, messages, &mut InPlace::default())
        .await
        .unwrap();
    terminal
}

/// A test backend that ends the reader of the loop: it drops the sender of the events at the
/// first draw that shows `until`. So the loop ends only after the screen shows the text.
struct EndsAt {
    inner: TestBackend,
    until: &'static str,
    sender: Option<mpsc::UnboundedSender<io::Result<Event>>>,
}

impl Backend for EndsAt {
    type Error = <TestBackend as Backend>::Error;

    fn draw<'a, I>(&mut self, content: I) -> Result<(), Self::Error>
    where
        I: Iterator<Item = (u16, u16, &'a ratatui::buffer::Cell)>,
    {
        self.inner.draw(content)
    }

    fn hide_cursor(&mut self) -> Result<(), Self::Error> {
        self.inner.hide_cursor()
    }

    fn show_cursor(&mut self) -> Result<(), Self::Error> {
        self.inner.show_cursor()
    }

    fn get_cursor_position(&mut self) -> Result<ratatui::layout::Position, Self::Error> {
        self.inner.get_cursor_position()
    }

    fn set_cursor_position<P: Into<ratatui::layout::Position>>(
        &mut self,
        position: P,
    ) -> Result<(), Self::Error> {
        self.inner.set_cursor_position(position)
    }

    fn clear(&mut self) -> Result<(), Self::Error> {
        self.inner.clear()
    }

    fn clear_region(&mut self, clear_type: ratatui::backend::ClearType) -> Result<(), Self::Error> {
        self.inner.clear_region(clear_type)
    }

    fn size(&self) -> Result<ratatui::layout::Size, Self::Error> {
        self.inner.size()
    }

    fn window_size(&mut self) -> Result<ratatui::backend::WindowSize, Self::Error> {
        self.inner.window_size()
    }

    fn flush(&mut self) -> Result<(), Self::Error> {
        self.inner.flush()
    }
}

impl PictureOutput for EndsAt {
    fn flush_pictures(&mut self, pictures: &mut PictureCache) -> io::Result<()> {
        if frame::buffer::text(self.inner.buffer()).contains(self.until) {
            self.sender = None;
        }
        self.inner.flush_pictures(pictures)
    }
}

#[tokio::test]
async fn a_held_key_comes_back_after_the_wait_without_a_new_event() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages) = session_on(dir.path(), Start::without_kitty());
    session.on_event(&shift('H'));
    let list = session.gear.app.library.lists[0].id;
    session
        .gear
        .app
        .select(crate::tui::gear::app::Selection::List(list));
    let (tx, mut events) = mpsc::unbounded_channel();
    // Alt+_ can start a Kitty answer, so the filter holds it.
    let alt_underscore = KeyEvent::new(KeyCode::Char('_'), KeyModifiers::ALT);
    for event in [key(KeyCode::Char('e')), Event::Key(alt_underscore)] {
        tx.send(Ok(event)).unwrap();
    }
    // No other event comes. Only the end of the wait gives the key to the prompt, and the
    // backend ends the reader when the prompt shows it.
    let backend = EndsAt {
        inner: TestBackend::new(80, 26),
        until: "ridge._",
        sender: Some(tx),
    };
    let mut terminal = Terminal::new(backend).unwrap();
    let mut lend = InPlace::default();
    let ran = session.event_loop(&mut terminal, &mut events, &mut messages, &mut lend);
    // The timeout only stops a failed test. A pass ends after `ANSWER_WAIT`.
    tokio::time::timeout(Duration::from_secs(20), ran)
        .await
        .expect("the held key did not come back")
        .unwrap();
    assert_eq!(prompt_text(&session.gear), "Three days on the ridge._");
}

#[tokio::test]
async fn a_message_of_a_task_reaches_its_tab_inside_the_loop() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(Paths::below(dir.path()).database_file()).unwrap();
    let (sender, mut messages) = mpsc::unbounded_channel();
    let data = (library(), Vec::new(), Vec::new());
    let paths = Paths::below(dir.path());
    let start = Start::without_kitty();
    let mut session = Session::new(&config(), paths, store, data, start, sender.clone());
    session.weather.app.fetching = true;
    sender.send(Msg::FetchEnded(0)).unwrap();
    let (tx, mut events) = mpsc::unbounded_channel();
    // The reader ends only after the loop waited once, so the message comes first.
    tokio::spawn(async move { drop(tx) });
    run(&mut session, &mut events, &mut messages).await;
    assert!(!session.weather.app.fetching);
}

#[tokio::test]
async fn the_loop_lends_the_terminal_to_the_editor_of_the_routes_tab() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages) = session_on(dir.path(), Start::without_kitty());
    Store::open(Paths::below(dir.path()).database_file())
        .unwrap()
        .add_adventure("Coast")
        .unwrap();
    session.routes.edit_text = add_line;
    let (tx, mut events) = mpsc::unbounded_channel();
    // L shows the Routes tab and loads the adventures of the store, e opens the notes.
    for event in [shift('L'), key(KeyCode::Char('e')), control_g()] {
        tx.send(Ok(event)).unwrap();
    }
    drop(tx);
    run(&mut session, &mut events, &mut messages).await;
    assert_eq!(session.bar.current, Tab::Routes);
    match &session.routes.app.overlay {
        Some(crate::tui::routes::app::Overlay::Prompt(prompt)) => {
            assert_eq!(prompt.field.text(), "\nDay 2");
        }
        other => panic!("no prompt: {other:?}"),
    }
}

#[test]
fn a_burst_of_messages_reaches_the_routes_tab_in_one_drain() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = session_on(dir.path(), Start::without_kitty());
    let spec = MapSpec {
        adventure: AdventureId(1),
        layer: MapLayer::default(),
        frame: MapFrame {
            zoom: 12,
            left: 0.0,
            top: 0.0,
            scale: 1.0,
            width: 8,
            height: 8,
        },
        strokes: Vec::new(),
        overlay: false,
        routes: &[],
        pins: Vec::new(),
        marker: None,
    };
    session.routes.app.map.loading = Some(spec.clone());
    session.routes.app.search_place("Talheim".to_owned());
    let hit = crate::geo::search::Hit {
        name: "Talheim".to_owned(),
        region: None,
        country: Some("Germany".to_owned()),
        country_code: Some("DE".to_owned()),
        latitude: 51.34,
        longitude: 12.37,
        timezone: None,
    };
    let (tx, mut queued) = mpsc::unbounded_channel();
    tx.send(Msg::PlacesFound {
        query: "Talheim".to_owned(),
        result: Ok(vec![hit]),
    })
    .unwrap();
    let picture = MapPicture {
        bitmap: Bitmap::Rgb(RgbImage::new(8, 8)),
        missing: 0,
        overlay_error: None,
    };
    let first = Msg::MapRendered {
        spec: spec.clone(),
        result: Ok(picture),
    };
    assert!(session.drain_messages(first, &mut queued));
    assert_eq!(session.routes.app.map.shown, Some(spec));
    assert_eq!(session.routes.app.map.loading, None);
    assert!(session.routes.app.place_picker().is_some());
}

#[tokio::test]
async fn the_loop_lends_the_terminal_to_the_file_picker_of_the_import_command() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages) = session_on(dir.path(), Start::without_kitty());
    Store::open(Paths::below(dir.path()).database_file())
        .unwrap()
        .add_adventure("Coast")
        .unwrap();
    let chooser = dir.path().join("chooser.txt");
    session.routes.use_file_picker(Some(
        FilePicker::from_config("fake {out}", None, chooser).unwrap(),
    ));
    session.routes.pick_files = |_picker, _dir| Ok(Vec::new());
    let (tx, mut events) = mpsc::unbounded_channel();
    // L shows the Routes tab, `:import` asks for the kind, and p asks the loop for the picker.
    let command = ":import"
        .chars()
        .map(|character| key(KeyCode::Char(character)));
    let keys = std::iter::once(shift('L'))
        .chain(command)
        .chain([key(KeyCode::Enter), key(KeyCode::Char('p'))]);
    for event in keys {
        tx.send(Ok(event)).unwrap();
    }
    drop(tx);
    let mut terminal = Terminal::new(TestBackend::new(80, 26)).unwrap();
    let mut lend = InPlace::default();
    session
        .event_loop(&mut terminal, &mut events, &mut messages, &mut lend)
        .await
        .unwrap();
    assert_eq!(lend.lent, 1);
    assert_eq!(session.routes.app.status.text, "No file picked.");
    assert_eq!(session.routes.app.overlay, None);
}
