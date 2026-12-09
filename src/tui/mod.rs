//! The terminal UI with vim keys. Four tabs share the screen: Weather, Routes, Transport and
//! Gear. Each tab has a list on the left and the content of the selected entry on the right. The
//! status bar with the tabs and the message row are at the bottom. This module sets up the
//! terminal and starts the reader thread. The session runs the loop.

pub(crate) mod clock;
mod command;
pub(crate) mod gear;
pub(crate) mod links;
pub(crate) use tuilibr::frame;
mod picker;
pub(crate) mod pictures;
mod prefix;
mod prompt;
pub(crate) mod routes;
pub(crate) mod session;
mod sources;
pub(crate) mod tabs;
pub(crate) mod transport;
pub(crate) mod weather;
mod web;

use std::{io, sync::Arc};

use anyhow::Context;
use crossterm::event::Event;
use ratatui::{
    Terminal,
    backend::{Backend, CrosstermBackend},
};
use tokio::sync::mpsc;
use tuilibr::{
    pictures::kitty::{Loops, protocol, query::LateAnswers},
    terminal::{
        LendError, Modes, ReaderPause,
        start::{Start, StartOptions},
    },
};

use crate::{
    config::Config,
    model::{Adventure, Library, Place},
    paths::Paths,
    store::Store,
    tui::session::{Lend, Session},
};

/// The cells of a help box on an 80x26 terminal: the box keeps a margin of 4 columns.
const HELP_COLUMNS: u16 = 80 - 4;

/// What the tabs start with: the library of the Gear tab, the places of the Weather tab and the
/// adventures of the Routes tab.
pub(crate) type Data = (Library, Vec<Place>, Vec<Adventure>);

/// The modes of the terminal for the run: the mouse for the clicks and the wheel, and the focus
/// reports so the pictures go out again when glisr gets the focus back.
const MODES: Modes = Modes {
    mouse: true,
    focus_reports: true,
    bracketed_paste: false,
    keyboard_enhancement: None,
};

/// Shows the tabs until `q`. The terminal goes back to its old state after an error too.
pub(crate) async fn run(
    config: &Config,
    paths: Paths,
    store: Store,
    data: Data,
) -> anyhow::Result<()> {
    tracing::info!(
        database = %paths.database_file().display(),
        lists = data.0.lists.len(),
        items = data.0.items.len(),
        places = data.1.len(),
        adventures = data.2.len(),
        "the TUI starts"
    );
    install_panic_hook();
    let mut terminal_session =
        tuilibr::terminal::Session::enter(MODES).context("enter raw mode")?;
    let result = run_in_terminal(config, paths, store, data, &mut terminal_session).await;
    if let Err(error) = terminal_session.restore() {
        tracing::warn!(%error, "give the terminal back");
    }
    result
}

/// The part of the run in raw mode. The caller gives the terminal back after an error too.
async fn run_in_terminal(
    config: &Config,
    paths: Paths,
    store: Store,
    data: Data,
    terminal_session: &mut tuilibr::terminal::Session,
) -> anyhow::Result<()> {
    let mut terminal =
        Terminal::new(CrosstermBackend::new(io::stdout())).context("start the terminal")?;
    let start = query_terminal(config.pictures);
    // The reader holds still while the editor of Ctrl-G or the file picker owns the terminal.
    let pause = Arc::new(ReaderPause::default());
    let mut events = terminal_events(Arc::clone(&pause))?;
    let (tx, mut messages) = mpsc::unbounded_channel();
    let mut session = Session::new(config, paths, store, data, start, tx);
    let result = session
        .event_loop(
            &mut terminal,
            &mut events,
            &mut messages,
            &mut Lender {
                session: terminal_session,
                pause: &pause,
            },
        )
        .await;
    // The terminal keeps each picture until a delete. The next program must not inherit it.
    if let Err(error) = session.delete_pictures(terminal.backend_mut()) {
        tracing::warn!(%error, "delete the pictures at the end");
    }
    result
}

/// The lend of the run: the reader holds still while the program owns the terminal.
struct Lender<'a> {
    session: &'a mut tuilibr::terminal::Session,
    pause: &'a ReaderPause,
}

impl<B: Backend> Lend<B> for Lender<'_> {
    fn lend<T>(
        &mut self,
        terminal: &mut Terminal<B>,
        run: impl FnOnce() -> T,
    ) -> Result<T, LendError<T>> {
        self.session.lend_keeping(terminal, Some(self.pause), run)
    }
}

/// A panic of the UI thread gives the terminal back before its message. A panic of a background
/// task goes to the log only, because tokio catches it and the TUI goes on. A message on stderr
/// breaks the screen.
fn install_panic_hook() {
    tuilibr::terminal::install_panic_hook_with(MODES, |info| {
        tracing::error!(%info, "a background task panicked");
    });
}

/// The start queries read the tty themselves, so they run in raw mode before the reader starts.
/// With `pictures = false`, no query goes out, and the glyphs show.
fn query_terminal(pictures: bool) -> Start {
    if !pictures {
        return Start::without_kitty();
    }
    let start = tuilibr::terminal::start::query(StartOptions {
        transfer_override: None,
        loops: Some(Loops::Ticks),
        ssh: false,
    });
    if start.owed != LateAnswers::default() {
        tracing::debug!(owed = ?start.owed, "the terminal owes answers of the start queries");
    }
    if !start.shows_pictures() {
        tracing::info!("the terminal answers no Kitty probe, glisr shows the glyphs");
    }
    tracing::info!(
        kitty = start.shows_pictures(),
        cell = ?start.cell,
        transfer = protocol::describe(start.backend.transfer()),
        "the answers of the terminal"
    );
    start
}

/// The reader thread of the crate sends each event into a channel. The channel ends after the
/// first read error. `pause` stops the reader while the editor owns the terminal.
fn terminal_events(
    pause: Arc<ReaderPause>,
) -> anyhow::Result<mpsc::UnboundedReceiver<io::Result<Event>>> {
    let (tx, rx) = mpsc::unbounded_channel();
    tuilibr::terminal::spawn_pausable_reader(pause, move |event| tx.send(event).is_ok())
        .context("start the terminal reader")?;
    Ok(rx)
}

#[cfg(test)]
mod tests {
    //! The parts of the setup that run without a terminal. The raw mode, the reader thread, the
    //! start queries and the panic hook need a tty.

    use super::*;

    #[test]
    fn without_pictures_the_start_asks_the_terminal_nothing() {
        let start = query_terminal(false);
        assert!(!start.shows_pictures());
        assert!(!start.kitty);
        assert_eq!(start.owed, LateAnswers::default());
    }
}
