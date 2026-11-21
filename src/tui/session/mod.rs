//! The session: the app state, the key map and the store, and the loop over the events of the
//! terminal. The icons render on the draw thread, so the loop waits on one channel only.

mod edit;
mod editor;
#[cfg(test)]
mod tests;

use std::{
    io,
    ops::ControlFlow,
    process::{self, Stdio},
    sync::mpsc::{Receiver, RecvTimeoutError},
    time::{Duration, Instant, SystemTime},
};

use anyhow::Context;
use crossterm::event::{Event, KeyCode, KeyEventKind, KeyModifiers, MouseEventKind};
use ratatui::{
    Terminal,
    backend::{Backend, CrosstermBackend},
};
use tuilibr::{
    terminal::{
        LendError,
        answers::{Filtered, LateAnswerFilter},
        start::Start,
    },
    text_field::editor::edit_text,
    time::MinuteClock,
};

use crate::{
    config::Config,
    model::Library,
    store::Store,
    tui::{
        app::{App, Command, is_web_url},
        draw::{self, Clock},
        frame,
        keys::KeyMap,
        pictures::PictureCache,
    },
};

pub(crate) use editor::Edited;

/// The wait of the loop runs on `Instant`, which stops while the Mac sleeps. The wall clock
/// decides whether the minute of the bar changed, also after a wake or a step back.
fn needs_draw(changed: bool, clock: &MinuteClock, now: SystemTime) -> bool {
    changed || clock.is_due(now)
}

/// A backend that sends the picture placements after the text of the frame.
pub(super) trait PictureOutput: Backend {
    /// Sends the placements of `pictures` to this backend.
    fn flush_pictures(&mut self, pictures: &mut PictureCache) -> io::Result<()>;
}

impl<W: io::Write> PictureOutput for CrosstermBackend<W> {
    fn flush_pictures(&mut self, pictures: &mut PictureCache) -> io::Result<()> {
        pictures.flush(self)
    }
}

#[cfg(test)]
impl PictureOutput for ratatui::backend::TestBackend {
    fn flush_pictures(&mut self, pictures: &mut PictureCache) -> io::Result<()> {
        pictures.flush(&mut Vec::new())
    }
}

/// The app state plus what the loop needs.
#[derive(Debug)]
pub(crate) struct Session {
    pub(crate) app: App,
    keys: KeyMap,
    store: Store,
    pictures: PictureCache,
    answer_keys: LateAnswerFilter,
    /// Opens the URL of a link. The tests put a function here that opens no browser.
    open_url: fn(&str) -> io::Result<()>,
    /// Ctrl-G in a text field asks for the editor. The loop opens it after the key.
    editor_pending: bool,
    /// Edits a text in the editor of the user. The tests put a function here that starts no
    /// editor.
    edit_text: fn(&str, bool) -> Edited,
}

impl Session {
    /// The app starts with the library of the store, the layout of the config and the answers of
    /// the terminal.
    pub(crate) fn new(config: &Config, library: Library, store: Store, terminal: Start) -> Self {
        Self {
            app: App::new(library, config.layout),
            keys: KeyMap::default(),
            store,
            pictures: PictureCache::new(terminal, config.pictures),
            answer_keys: LateAnswerFilter::new(terminal.owed),
            open_url: open_in_browser,
            editor_pending: false,
            edit_text: |text, multi_line| edit_text(text, multi_line),
        }
    }

    /// Deletes the pictures before the terminal returns to its old state.
    pub(super) fn delete_pictures(&mut self, out: &mut impl io::Write) -> io::Result<()> {
        self.pictures.delete_all(out)
    }

    /// Runs until the user quits or the reader thread ends. The loop draws after each event that
    /// can change the screen, at each full minute, and while picture placements wait for a flush.
    /// `lend` gives the terminal to the editor of Ctrl-G.
    pub(crate) fn event_loop<B: PictureOutput>(
        &mut self,
        terminal: &mut Terminal<B>,
        events: &Receiver<io::Result<Event>>,
        lend: &mut impl FnMut(
            &mut Terminal<B>,
            &mut dyn FnMut() -> Edited,
        ) -> Result<Edited, LendError<Edited>>,
    ) -> anyhow::Result<()>
    where
        B::Error: Send + Sync + 'static,
    {
        let mut changed = true;
        let mut clock = MinuteClock::drawn_at(SystemTime::now());
        loop {
            // One reading before the draw: a draw that crosses a minute then draws again.
            let now = SystemTime::now();
            let pictures_changed = self.pictures.has_waiting() || self.pictures.has_lost();
            if needs_draw(changed || pictures_changed, &clock, now) {
                self.draw_frame(terminal)?;
                clock = MinuteClock::drawn_at(now);
            }
            let next_minute = frame::until_next_minute(SystemTime::now());
            let answer_wait = self.answer_keys.wait(Instant::now());
            let wait = answer_wait.map_or(next_minute, |wait| wait.min(next_minute));
            let wait = if self.pictures.has_waiting() {
                Duration::ZERO
            } else {
                wait
            };
            let read = match events.recv_timeout(wait) {
                Ok(Ok(event)) => self.answer_keys.read(event, Instant::now()),
                Ok(Err(error)) => return Err(error).context("read the terminal"),
                Err(RecvTimeoutError::Timeout) => self.answer_keys.release_stale(Instant::now()),
                Err(RecvTimeoutError::Disconnected) => return Ok(()),
            };
            match self.on_filtered(read) {
                ControlFlow::Continue(draw) => changed = draw,
                ControlFlow::Break(()) => return Ok(()),
            }
            if std::mem::take(&mut self.editor_pending) {
                self.run_editor(terminal, lend);
                changed = true;
            }
        }
    }

    /// Draws the text first, then places the pictures on their cells.
    fn draw_frame<B: PictureOutput>(&mut self, terminal: &mut Terminal<B>) -> anyhow::Result<()>
    where
        B::Error: Send + Sync + 'static,
    {
        terminal
            .draw(|frame| {
                draw::draw(frame, &mut self.app, &mut self.pictures, &Clock::system());
            })
            .context("draw the screen")?;
        terminal
            .backend_mut()
            .flush_pictures(&mut self.pictures)
            .context("send the pictures")
    }

    /// Handles terminal answers before the events of the same read. A resize and a focus gain
    /// invalidate the terminal screen. A lost picture needs a draw so its pixels go out again.
    fn on_filtered(&mut self, read: Filtered) -> ControlFlow<(), bool> {
        for answer in &read.answers {
            self.pictures.answer(answer);
        }
        let mut changed = self.pictures.has_lost();
        for event in read.events {
            match event {
                Event::Resize(columns, rows) => self.pictures.resized(columns, rows),
                Event::FocusGained => self.pictures.focus_gained(),
                _ => {}
            }
            match self.on_input(&event) {
                ControlFlow::Continue(draw) => changed |= draw,
                ControlFlow::Break(()) => return ControlFlow::Break(()),
            }
        }
        ControlFlow::Continue(changed)
    }

    /// Hands one event to the app. `Break` quits. Else the flag tells whether the screen needs
    /// a draw.
    pub(crate) fn on_input(&mut self, event: &Event) -> ControlFlow<(), bool> {
        if self.on_event(event) {
            return ControlFlow::Break(());
        }
        ControlFlow::Continue(changes_screen(event))
    }

    /// When the user quits, the result is `true`.
    fn on_event(&mut self, event: &Event) -> bool {
        let key = match event {
            Event::Key(key) => key,
            // A pointer move carries no action and keeps the text on the screen.
            Event::Mouse(mouse) if mouse_acts(mouse.kind) => {
                let command = self.app.mouse(*mouse);
                return self.run(command);
            }
            _ => return false,
        };
        if key.kind == KeyEventKind::Release {
            return false;
        }
        // `Ctrl-c` quits in every mode, in the filter input too.
        if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
            return true;
        }
        self.app.status.clear();
        // Ctrl-G in a text field opens the editor after this key.
        if editor::opens_editor(key) && self.app.editor_text().is_some() {
            self.editor_pending = true;
            return false;
        }
        // The filter input takes the letters, so `q` and `j` go into the text.
        if self.app.filtering() {
            self.app.filter_key(*key);
            return false;
        }
        // A dialog takes the plain key, so its letters never reach the key map.
        if self.app.in_dialog() {
            let command = self.app.dialog_key(*key);
            return self.run(command);
        }
        let Some(action) = self.keys.action(*key) else {
            return false;
        };
        let command = self.app.apply(action);
        self.run(command)
    }

    /// Runs the command of the app. An edit goes to the store, and the app then gets the new
    /// library before the next draw. The result is `true` when the user quits.
    fn run(&mut self, command: Option<Command>) -> bool {
        match command {
            Some(Command::Quit) => true,
            Some(Command::Edit(change)) => {
                let result = edit::run(&self.store, &change)
                    .and_then(|target| Ok((self.store.load()?, target)));
                self.app.edited(result);
                false
            }
            Some(Command::Open(url)) => {
                self.open(&url);
                false
            }
            None => false,
        }
    }

    /// Opens the web URL of a link. A failure shows in the message row.
    fn open(&mut self, url: &str) {
        let result = if is_web_url(url) {
            (self.open_url)(url)
        } else {
            Err(io::Error::other(
                "only a URL with https:// or http:// opens",
            ))
        };
        match result {
            Ok(()) => format!("opened {url}").clone_into(&mut self.app.status.text),
            Err(error) => {
                tracing::warn!("open {url} failed: {error}");
                self.app.status.error = Some(format!("cannot open {url}: {error}"));
            }
        }
    }
}

/// Opens `url` with the macOS command `open`, so the default browser shows it. The TUI owns the
/// terminal, so `open` gets no standard streams.
fn open_in_browser(url: &str) -> io::Result<()> {
    let status = process::Command::new("open")
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!("open ended with {status}")))
    }
}

/// The mouse events that `App::mouse` acts on.
const fn mouse_acts(kind: MouseEventKind) -> bool {
    matches!(
        kind,
        MouseEventKind::Down(_) | MouseEventKind::ScrollUp | MouseEventKind::ScrollDown
    )
}

/// `false` for the events that `on_event` ignores. Mouse capture reports every drag, and a draw
/// for each one costs time but changes nothing.
fn changes_screen(event: &Event) -> bool {
    match event {
        Event::Key(key) => key.kind != KeyEventKind::Release,
        Event::Mouse(mouse) => mouse_acts(mouse.kind),
        Event::Resize(..) | Event::FocusGained => true,
        _ => false,
    }
}
