//! The screen of the Transport tab on a test backend: the search at the top, the transports under
//! it, the results and the legs on the right, the bar with the attribution, the message row, the
//! pickers and the help.

mod detail;
mod list;
mod search;

use crossterm::event::{KeyCode, KeyEvent};
use jiff::{Timestamp, tz::TimeZone};
use ratatui::{Terminal, backend::TestBackend};
use tuilibr::{frame::CellSize, terminal::start::Start, text_field::TextField};

use super::*;
use crate::{
    geo::search::Hit,
    model::{Coordinate, TransportId},
    transit::SOURCES,
    tui::transport::{
        app::{
            Field, KnownPlace, Results,
            tests::{app, bare_app, found, list_search, ridge_transport, transport},
        },
        keys::Action,
    },
};

/// Draws `app` with `pictures` on a terminal of `width` × `height` cells.
fn drawn(
    app: &mut App,
    pictures: &mut PictureCache,
    width: u16,
    height: u16,
) -> Terminal<TestBackend> {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    let clock = Clock {
        now: Timestamp::UNIX_EPOCH,
        zone: TimeZone::UTC,
    };
    let mut bar = TabBar::new(Tab::Transport);
    terminal
        .draw(|frame| draw(frame, app, pictures, &clock, &mut bar))
        .unwrap();
    terminal
}

/// The screen of `app` without pictures at 140 columns, so the right groups of the bar show.
fn screen(app: &mut App, height: u16) -> String {
    let mut pictures = PictureCache::new(Start::without_kitty(), true);
    let terminal = drawn(app, &mut pictures, 140, height);
    frame::buffer::joined(terminal.backend().buffer())
}
