//! The terminal UI with vim keys. The closet and the lists are on the left, and the content of
//! the selected entry on the right. The status bar and the message row are at the bottom. This
//! module sets up the terminal and starts the reader thread. The session runs the loop.

mod app;
mod colors;
mod draw;
mod format;
pub(crate) use tuilibr::frame;
mod help;
mod keys;
mod mouse;
mod pictures;
mod session;

use std::{
    io,
    sync::{Arc, mpsc},
};

use anyhow::Context;
use crossterm::event::Event;
use ratatui::{Terminal, backend::CrosstermBackend};
use tuilibr::{
    pictures::kitty::{Loops, protocol, query::LateAnswers},
    terminal::{
        Modes, ReaderPause,
        start::{Start, StartOptions},
    },
};

use crate::{config::Config, model::Library, paths::Paths, store::Store, tui::session::Session};

/// The modes of the terminal for the run: the mouse for the clicks and the wheel, and the focus
/// reports so the pictures go out again when glisr gets the focus back.
const MODES: Modes = Modes {
    mouse: true,
    focus_reports: true,
    bracketed_paste: false,
    keyboard_enhancement: None,
};

/// Shows the library of `store` until `q`. The terminal goes back to its old state also after an
/// error.
pub(crate) fn run(
    config: &Config,
    library: Library,
    store: Store,
    paths: &Paths,
) -> anyhow::Result<()> {
    tracing::info!(
        database = %paths.database_file().display(),
        lists = library.lists.len(),
        items = library.items.len(),
        "the TUI starts"
    );
    tuilibr::terminal::install_panic_hook(MODES);
    let mut terminal_session =
        tuilibr::terminal::Session::enter(MODES).context("enter raw mode")?;
    let result = Terminal::new(CrosstermBackend::new(io::stdout()))
        .context("start the terminal")
        .and_then(|mut terminal| {
            let start = query_terminal(config.pictures);
            // The reader holds still while the editor of Ctrl-G owns the terminal.
            let pause = Arc::new(ReaderPause::default());
            let events = terminal_events(Arc::clone(&pause))?;
            let mut session = Session::new(config, library, store, start);
            let result = session.event_loop(&mut terminal, &events, &mut |terminal, work| {
                terminal_session.lend_keeping(terminal, Some(&pause), work)
            });
            // The terminal keeps each picture until a delete. The next program must not inherit it.
            if let Err(error) = session.delete_pictures(terminal.backend_mut()) {
                tracing::warn!(%error, "delete the pictures at the end");
            }
            result
        });
    if let Err(error) = terminal_session.restore() {
        tracing::warn!(%error, "give the terminal back");
    }
    result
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
fn terminal_events(pause: Arc<ReaderPause>) -> anyhow::Result<mpsc::Receiver<io::Result<Event>>> {
    let (tx, rx) = mpsc::channel();
    tuilibr::terminal::spawn_pausable_reader(pause, move |event| tx.send(event).is_ok())
        .context("start the terminal reader")?;
    Ok(rx)
}
