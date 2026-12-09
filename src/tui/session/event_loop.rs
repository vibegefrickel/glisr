//! The loop of the session: it waits for the events, the messages and the next minute, draws
//! the current tab with its pictures and lends the terminal to the editor of Ctrl-G and to the
//! file picker of `:import`.

use std::{
    io,
    ops::ControlFlow,
    time::{Duration, Instant, SystemTime},
};

use anyhow::Context;
use crossterm::event::Event;
use ratatui::{
    Terminal,
    backend::{Backend, CrosstermBackend},
};
use tokio::sync::mpsc;
use tuilibr::{terminal::LendError, text_field::editor::Edited, time::MinuteClock};

use super::Session;
use crate::{
    msg::Msg,
    tui::{
        clock::Clock, frame, gear::draw as gear_draw, pictures::PictureCache,
        routes::draw as routes_draw, tabs::Tab, transport::draw as transport_draw,
        weather::draw as weather_draw,
    },
};

/// The wait of the loop runs on `Instant`, which stops while the Mac sleeps. The wall clock
/// decides whether the minute of the bar changed, also after a wake or a step back.
pub(super) fn needs_draw(changed: bool, clock: &MinuteClock, now: SystemTime) -> bool {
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

/// Gives the terminal to a program, such as the editor of Ctrl-G or the file picker of
/// `:import`, and takes it back. The tests run the work in place.
pub(crate) trait Lend<B: Backend> {
    /// Runs `run` while the program owns the terminal. A failed take-back keeps its value.
    fn lend<T>(
        &mut self,
        terminal: &mut Terminal<B>,
        run: impl FnOnce() -> T,
    ) -> Result<T, LendError<T>>;
}

#[cfg(test)]
impl PictureOutput for ratatui::backend::TestBackend {
    fn flush_pictures(&mut self, pictures: &mut PictureCache) -> io::Result<()> {
        pictures.flush(&mut Vec::new())
    }
}

impl Session {
    /// Runs until the user quits or the reader thread ends. The loop draws after each event that
    /// can change the screen, at each full minute, after a message of a task, while picture
    /// placements wait for a flush, and when a held picture can go out again. `lend` gives the
    /// terminal to the editor of Ctrl-G and to the file picker of `:import`.
    pub(crate) async fn event_loop<B: PictureOutput>(
        &mut self,
        terminal: &mut Terminal<B>,
        events: &mut mpsc::UnboundedReceiver<io::Result<Event>>,
        messages: &mut mpsc::UnboundedReceiver<Msg>,
        lend: &mut impl Lend<B>,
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
            // Each wake at the release draws and flushes, so the release ends and the loop does
            // not spin on a past deadline.
            let release = self
                .pictures
                .next_held_release()
                .map(|at| at.saturating_duration_since(Instant::now()));
            let flow = tokio::select! {
                event = events.recv() => match event {
                    Some(Ok(event)) => {
                        let read = self.answer_keys.read(event, Instant::now());
                        self.on_filtered(read)
                    }
                    Some(Err(error)) => return Err(error).context("read the terminal"),
                    None => return Ok(()),
                },
                () = after(hold) => {
                    let read = self.answer_keys.release_stale(Instant::now());
                    self.on_filtered(read)
                }
                Some(message) = messages.recv() => {
                    ControlFlow::Continue(self.drain_messages(message, messages))
                }
                () = after(release) => ControlFlow::Continue(true),
                () = tokio::time::sleep(frame::until_next_minute(SystemTime::now())) => {
                    ControlFlow::Continue(true)
                }
                () = std::future::ready(()), if waiting => ControlFlow::Continue(true),
            };
            let ControlFlow::Continue(draw) = flow else {
                return Ok(());
            };
            changed = draw;
            if self.run_lends(terminal, lend) {
                changed = true;
            }
        }
    }

    /// Opens the editor of Ctrl-G for the tab that asked for it, and the file picker of `:import`.
    /// When a program ran, the result is `true`.
    fn run_lends<B: PictureOutput>(
        &mut self,
        terminal: &mut Terminal<B>,
        lend: &mut impl Lend<B>,
    ) -> bool {
        let gear = self.gear.take_editor_pending();
        let routes = self.routes.take_editor_pending();
        let mut lend_editor = |terminal: &mut Terminal<B>, work: &mut dyn FnMut() -> Edited| {
            lend.lend(terminal, work)
        };
        if gear {
            self.gear.run_editor(terminal, &mut lend_editor);
        }
        if routes {
            self.routes.run_editor(terminal, &mut lend_editor);
        }
        let picked = self.routes.run_file_picker(terminal, lend);
        let lent = gear || routes || picked;
        if lent {
            // The program drew over the screen, so every picture goes out again.
            self.pictures.cleared();
        }
        lent
    }

    /// Draws the text of the current tab first, then places the pictures on their cells.
    pub(super) fn draw_frame<B: PictureOutput>(
        &mut self,
        terminal: &mut Terminal<B>,
    ) -> anyhow::Result<()>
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
                    Tab::Transport => {
                        transport_draw::draw(
                            frame,
                            &mut self.transport.app,
                            &mut self.pictures,
                            &clock,
                            bar,
                        );
                    }
                }
            })
            .context("draw the screen")?;
        // A draw of the Routes tab that missed the map picture starts its task. The draw of the
        // minute tick also asks again for a forecast after a failed fetch.
        if self.bar.current == Tab::Routes {
            self.routes.load_map(self.pictures.palette());
            self.routes.follow_forecast();
        }
        terminal
            .backend_mut()
            .flush_pictures(&mut self.pictures)
            .context("send the pictures")
    }
}

/// Ends after `wait`: the time until held keys come back, or until a held picture goes out
/// again. Without a wait, it never ends.
async fn after(wait: Option<Duration>) {
    match wait {
        Some(wait) => tokio::time::sleep(wait).await,
        None => std::future::pending().await,
    }
}
