//! The session: the app state, the key map and the store, and the loop over the events of the
//! terminal. glisr has no background task, so the loop waits on one channel only.

mod edit;
#[cfg(test)]
mod tests;

use std::{
    io,
    ops::ControlFlow,
    sync::mpsc::{Receiver, RecvTimeoutError},
    time::SystemTime,
};

use anyhow::Context;
use crossterm::event::{Event, KeyCode, KeyEventKind, KeyModifiers, MouseEventKind};
use ratatui::{Terminal, backend::Backend};
use tuilibr::time::MinuteClock;

use crate::{
    config::Config,
    model::Library,
    store::Store,
    tui::{
        app::{App, Command},
        draw::{self, Clock},
        frame,
        keys::KeyMap,
    },
};

/// The wait of the loop runs on `Instant`, which stops while the Mac sleeps. The wall clock
/// decides whether the minute of the bar changed, also after a wake or a step back.
fn needs_draw(changed: bool, clock: &MinuteClock, now: SystemTime) -> bool {
    changed || clock.is_due(now)
}

/// The app state plus what the loop needs.
#[derive(Debug)]
pub(crate) struct Session {
    pub(crate) app: App,
    keys: KeyMap,
    store: Store,
}

impl Session {
    /// The app starts with the library of the store and the layout of the config.
    pub(crate) fn new(config: &Config, library: Library, store: Store) -> Self {
        Self {
            app: App::new(library, config.layout),
            keys: KeyMap::default(),
            store,
        }
    }

    /// Runs until the user quits or the reader thread ends. The loop draws after each event that
    /// can change the screen, and at each full minute for the clock of the status bar.
    pub(crate) fn event_loop<B: Backend>(
        &mut self,
        terminal: &mut Terminal<B>,
        events: &Receiver<io::Result<Event>>,
    ) -> anyhow::Result<()>
    where
        B::Error: Send + Sync + 'static,
    {
        let mut changed = true;
        let mut clock = MinuteClock::drawn_at(SystemTime::now());
        loop {
            // One reading before the draw: a draw that crosses a minute then draws again.
            let now = SystemTime::now();
            if needs_draw(changed, &clock, now) {
                terminal
                    .draw(|frame| draw::draw(frame, &mut self.app, &Clock::system()))
                    .context("draw the screen")?;
                clock = MinuteClock::drawn_at(now);
            }
            changed = match events.recv_timeout(frame::until_next_minute(SystemTime::now())) {
                Ok(Ok(event)) => match self.on_input(&event) {
                    ControlFlow::Continue(draw) => draw,
                    ControlFlow::Break(()) => return Ok(()),
                },
                Ok(Err(error)) => return Err(error).context("read the terminal"),
                Err(RecvTimeoutError::Timeout) => false,
                Err(RecvTimeoutError::Disconnected) => return Ok(()),
            };
        }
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
            None => false,
        }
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
