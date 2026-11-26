//! The session: the four tabs, the shared picture cache and the loop over the events of the
//! terminal and the messages of the background tasks. The key `H`, the key `L` and a click on a
//! tab change the tab. Every other event goes to the session of the current tab.

pub(crate) mod gear;
pub(crate) mod routes;
#[cfg(test)]
mod tests;
pub(crate) mod weather;

use std::{
    io,
    ops::ControlFlow,
    time::{Duration, Instant, SystemTime},
};

use anyhow::Context;
use crossterm::event::{
    Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEventKind,
};
use ratatui::{
    Terminal,
    backend::{Backend, CrosstermBackend},
};
use tokio::sync::mpsc;
use tuilibr::{
    terminal::{
        LendError,
        answers::{Filtered, LateAnswerFilter},
        start::Start,
    },
    text_field::editor::Edited,
    time::MinuteClock,
};

use crate::{
    config::Config,
    msg::Msg,
    paths::Paths,
    store::Store,
    tui::{
        Data,
        clock::Clock,
        empty, frame,
        gear::draw as gear_draw,
        pictures::PictureCache,
        routes::draw as routes_draw,
        tabs::{Tab, TabBar},
        weather::draw as weather_draw,
    },
};

/// The wait of the loop runs on `Instant`, which stops while the Mac sleeps. The wall clock
/// decides whether the minute of the bar changed, also after a wake or a step back.
fn needs_draw(changed: bool, clock: &MinuteClock, now: SystemTime) -> bool {
    changed || clock.is_due(now)
}

/// A backend that sends the picture placements after the text of the frame.
pub(crate) trait PictureOutput: Backend {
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

/// The tabs plus what the loop needs.
pub(crate) struct Session {
    /// The tab on the screen and the areas of the tabs on the bar of the last draw.
    bar: TabBar,
    gear: gear::Session,
    routes: routes::Session,
    weather: weather::Session,
    pictures: PictureCache,
    answer_keys: LateAnswerFilter,
    /// The layout of the empty tab.
    panes: frame::Panes,
}

impl Session {
    /// The tabs start with the library, the places and the adventures of the store, the layout of the config and
    /// the answers of the terminal. glisr starts on the Weather tab.
    pub(crate) fn new(
        config: &Config,
        paths: Paths,
        store: Store,
        data: Data,
        terminal: Start,
        tx: mpsc::UnboundedSender<Msg>,
    ) -> Self {
        let (library, places, adventures) = data;
        Self {
            bar: TabBar::new(Tab::Weather),
            gear: gear::Session::new(config, library, store.clone()),
            routes: routes::Session::new(
                config,
                store.clone(),
                adventures,
                tx.clone(),
                paths.tiles_dir(),
            ),
            weather: weather::Session::new(config, paths, store, places, tx),
            pictures: PictureCache::new(terminal, config.pictures),
            answer_keys: LateAnswerFilter::new(terminal.owed),
            panes: frame::Panes::new(config.layout, true),
        }
    }

    /// Deletes the pictures before the terminal returns to its old state.
    pub(super) fn delete_pictures(&mut self, out: &mut impl io::Write) -> io::Result<()> {
        self.pictures.delete_all(out)
    }

    /// Runs until the user quits or the reader thread ends. The loop draws after each event that
    /// can change the screen, at each full minute, after a message of a task, and while picture
    /// placements wait for a flush. `lend` gives the terminal to the editor of Ctrl-G.
    pub(crate) async fn event_loop<B: PictureOutput>(
        &mut self,
        terminal: &mut Terminal<B>,
        events: &mut mpsc::UnboundedReceiver<io::Result<Event>>,
        messages: &mut mpsc::UnboundedReceiver<Msg>,
        lend: &mut impl FnMut(
            &mut Terminal<B>,
            &mut dyn FnMut() -> Edited,
        ) -> Result<Edited, LendError<Edited>>,
    ) -> anyhow::Result<()>
    where
        B::Error: Send + Sync + 'static,
    {
        self.weather.start_fetch();
        let mut changed = true;
        let mut clock = MinuteClock::drawn_at(SystemTime::now());
        loop {
            // One reading before the draw: a draw that crosses a minute then draws again.
            let now = SystemTime::now();
            if needs_draw(changed || self.pictures.has_lost(), &clock, now) {
                self.draw_frame(terminal)?;
                clock = MinuteClock::drawn_at(now);
            }
            // A frame with more new pixels than one flush carries sends the rest with the next
            // draws. The events still get their turn between two draws.
            let waiting = self.pictures.has_waiting();
            let hold = self.answer_keys.wait(Instant::now());
            let flow = tokio::select! {
                event = events.recv() => match event {
                    Some(Ok(event)) => {
                        let read = self.answer_keys.read(event, Instant::now());
                        self.on_filtered(read)
                    }
                    Some(Err(error)) => return Err(error).context("read the terminal"),
                    None => return Ok(()),
                },
                () = hold_end(hold) => {
                    let read = self.answer_keys.release_stale(Instant::now());
                    self.on_filtered(read)
                }
                Some(message) = messages.recv() => {
                    ControlFlow::Continue(self.drain_messages(message, messages))
                }
                () = tokio::time::sleep(frame::until_next_minute(SystemTime::now())) => {
                    ControlFlow::Continue(true)
                }
                () = std::future::ready(()), if waiting => ControlFlow::Continue(true),
            };
            let ControlFlow::Continue(draw) = flow else {
                return Ok(());
            };
            changed = draw;
            if self.gear.take_editor_pending() {
                self.gear.run_editor(terminal, lend);
                // The editor drew over the screen, so every picture goes out again.
                self.pictures.cleared();
                changed = true;
            }
        }
    }

    /// Draws the text of the current tab first, then places the pictures on their cells.
    fn draw_frame<B: PictureOutput>(&mut self, terminal: &mut Terminal<B>) -> anyhow::Result<()>
    where
        B::Error: Send + Sync + 'static,
    {
        let clock = Clock::system();
        terminal
            .draw(|frame| {
                let bar = &mut self.bar;
                match bar.current {
                    Tab::Weather => weather_draw::draw(
                        frame,
                        &mut self.weather.app,
                        &mut self.pictures,
                        &clock,
                        bar,
                    ),
                    Tab::Gear => {
                        gear_draw::draw(frame, &mut self.gear.app, &mut self.pictures, &clock, bar);
                    }
                    Tab::Routes => routes_draw::draw(
                        frame,
                        &mut self.routes.app,
                        &mut self.pictures,
                        &clock,
                        bar,
                    ),
                    Tab::Transport => empty::draw(frame, self.panes, bar, &clock),
                }
            })
            .context("draw the screen")?;
        // A draw of the Routes tab that missed the map picture starts its task.
        if self.bar.current == Tab::Routes {
            self.routes.load_map(self.pictures.palette());
        }
        terminal
            .backend_mut()
            .flush_pictures(&mut self.pictures)
            .context("send the pictures")
    }

    /// A burst of messages costs one draw, not one each.
    fn drain_messages(&mut self, first: Msg, messages: &mut mpsc::UnboundedReceiver<Msg>) -> bool {
        let mut changed = self.on_message(first);
        while let Ok(message) = messages.try_recv() {
            changed |= self.on_message(message);
        }
        changed
    }

    /// The Routes tab takes the shapes and the maps of its tasks. The Weather tab takes the other
    /// messages.
    fn on_message(&mut self, message: Msg) -> bool {
        match message {
            Msg::ShapesLoaded { .. } => self.routes.on_message(message),
            Msg::MapRendered { spec, result } => {
                self.routes.map_rendered(spec, result, &mut self.pictures)
            }
            _ => self.weather.on_message(message),
        }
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
            if self.on_event(&event) {
                return ControlFlow::Break(());
            }
            changed |= changes_screen(&event);
        }
        ControlFlow::Continue(changed)
    }

    /// Changes the tab, or hands the event to the session of the current tab. When the user
    /// quits, the result is `true`.
    fn on_event(&mut self, event: &Event) -> bool {
        if let Some(tab) = self.tab_for(event) {
            self.weather.left_tab();
            self.routes.left_tab();
            self.gear.left_tab();
            self.bar.current = tab;
            return false;
        }
        match self.bar.current {
            Tab::Weather => self.weather.on_event(event),
            Tab::Gear => self.gear.on_event(event),
            Tab::Routes => self.routes.on_event(event),
            Tab::Transport => quits(event),
        }
    }

    /// The tab that `event` asks for: `H` and `L` step through the tabs, and a click selects
    /// the tab under it. A text input, a dialog or the help keeps the keys and the clicks.
    fn tab_for(&self, event: &Event) -> Option<Tab> {
        let takes_letters = match self.bar.current {
            Tab::Weather => self.weather.takes_letters(),
            Tab::Gear => self.gear.takes_letters(),
            Tab::Routes => self.routes.takes_letters(),
            Tab::Transport => false,
        };
        if takes_letters {
            return None;
        }
        match event {
            Event::Key(key) if key.kind != KeyEventKind::Release && is_plain(key) => {
                match key.code {
                    KeyCode::Char('H') => Some(self.bar.current.previous()),
                    KeyCode::Char('L') => Some(self.bar.current.next()),
                    _ => None,
                }
            }
            Event::Mouse(mouse) if mouse.kind == MouseEventKind::Down(MouseButton::Left) => {
                self.bar.tab_at(mouse.column, mouse.row)
            }
            _ => None,
        }
    }
}

/// `true` for a key without Ctrl and Alt. Shift is part of an upper-case letter.
fn is_plain(key: &KeyEvent) -> bool {
    !key.modifiers
        .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT)
}

/// The keys of an empty tab: `q` and Ctrl-c quit.
fn quits(event: &Event) -> bool {
    let Event::Key(key) = event else {
        return false;
    };
    key.kind != KeyEventKind::Release
        && match key.code {
            KeyCode::Char('q') => is_plain(key),
            KeyCode::Char('c') => key.modifiers.contains(KeyModifiers::CONTROL),
            _ => false,
        }
}

/// The mouse events that the apps act on.
pub(super) const fn mouse_acts(kind: MouseEventKind) -> bool {
    matches!(
        kind,
        MouseEventKind::Down(_) | MouseEventKind::ScrollUp | MouseEventKind::ScrollDown
    )
}

/// Ends after `hold`, the time until held keys come back. Without a hold, it never ends.
async fn hold_end(hold: Option<Duration>) {
    match hold {
        Some(wait) => tokio::time::sleep(wait).await,
        None => std::future::pending().await,
    }
}

/// `false` for the events that `on_event` ignores. Mouse capture reports every pointer move,
/// and a draw for each move costs time but changes nothing.
fn changes_screen(event: &Event) -> bool {
    match event {
        Event::Key(key) => key.kind != KeyEventKind::Release,
        Event::Mouse(mouse) => mouse_acts(mouse.kind),
        Event::Resize(..) | Event::FocusGained => true,
        _ => false,
    }
}
