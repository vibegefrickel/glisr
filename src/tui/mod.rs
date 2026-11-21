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
mod session;

use std::{io, sync::mpsc};

use anyhow::Context;
use crossterm::event::Event;
use ratatui::{Terminal, backend::CrosstermBackend};
use tuilibr::terminal::Modes;

use crate::{config::Config, model::Library, paths::Paths, store::Store, tui::session::Session};

/// The modes of the terminal for the run: the mouse for the clicks and the wheel. glisr shows no
/// pictures, so it needs no focus reports.
const MODES: Modes = Modes {
    mouse: true,
    focus_reports: false,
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
            let events = terminal_events()?;
            Session::new(config, library, store).event_loop(&mut terminal, &events)
        });
    if let Err(error) = terminal_session.restore() {
        tracing::warn!(%error, "give the terminal back");
    }
    result
}

/// The reader thread of the crate sends each event into a channel. The channel ends after the
/// first read error.
fn terminal_events() -> anyhow::Result<mpsc::Receiver<io::Result<Event>>> {
    let (tx, rx) = mpsc::channel();
    tuilibr::terminal::spawn_reader(move |event| tx.send(event).is_ok())
        .context("start the terminal reader")?;
    Ok(rx)
}
