//! The screen of the Routes tab on a test terminal.

mod areas;
mod boxes;
mod edits;
mod header;
mod icons;
mod layout;
mod legend;
mod links;
mod merge;
mod mouse;
mod pois;
mod profile;
mod tiles;
mod tracks;
mod zoom;

use jiff::{Timestamp, tz::TimeZone};
use ratatui::{Terminal, backend::TestBackend, style::Color};
use tuilibr::terminal::start::Start;

use super::*;
use crate::tracks::shape::Shapes;
use crate::tui::routes::{
    app::{
        DetailBox,
        tests::{app, shape},
    },
    keys::Action,
};

/// Draws `app` on a terminal of `width` × `height` cells without pictures.
fn drawn(app: &mut App, width: u16, height: u16) -> Terminal<TestBackend> {
    let mut pictures = PictureCache::new(Start::without_kitty(), true);
    drawn_with(app, &mut pictures, width, height)
}

/// Draws `app` on a terminal of `width` × `height` cells with `pictures`.
fn drawn_with(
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
    let mut tabs = TabBar::new(Tab::Routes);
    terminal
        .draw(|frame| draw(frame, app, pictures, &clock, &mut tabs))
        .unwrap();
    terminal
}

fn rows(terminal: &Terminal<TestBackend>) -> Vec<String> {
    frame::buffer::rows(terminal.backend().buffer())
}

fn screen(terminal: &Terminal<TestBackend>) -> String {
    rows(terminal).join("\n")
}

/// The screen of 100 x 34 cells with the column scrolled to its end, where the attribution of
/// the map stands. The scroll goes back to the top.
fn end_screen(app: &mut App, pictures: &mut PictureCache) -> String {
    app.detail_scroll = usize::MAX;
    let text = screen(&drawn_with(app, pictures, 100, 34));
    app.detail_scroll = 0;
    text
}

/// The rows of the top and the bottom border of the box `title`: the first row with the title
/// and the next row that ends its left border.
fn box_rows(rows: &[String], title: &str) -> Option<(usize, usize)> {
    let corner = format!("╭─ {title} ");
    let top = rows.iter().position(|row| row.contains(&corner))?;
    // The first row without the left border of the box in its column, so a popup inside the box
    // does not end it, and the border of the pane ends a cut box. The column counts from the
    // right, because the glyphs of the list take two cells.
    let from_end = |row: &str, column: usize| row.chars().rev().nth(column);
    let column = rows[top].rsplit(&corner).next()?.chars().count() + corner.chars().count() - 1;
    let bottom = top
        + 1
        + rows[top + 1..]
            .iter()
            .position(|row| from_end(row, column) != Some('│'))?;
    Some((top, bottom))
}

/// The app with the cursor on the done trip with both tracks.
fn on_ridge() -> App {
    let mut app = app();
    app.select(2);
    app
}

/// The colours of the braille dots on the screen.
fn dot_colors(terminal: &Terminal<TestBackend>) -> Vec<Color> {
    let buffer = terminal.backend().buffer();
    buffer
        .content()
        .iter()
        .filter(|cell| {
            cell.symbol()
                .chars()
                .next()
                .is_some_and(|character| ('\u{2801}'..='\u{28ff}').contains(&character))
        })
        .filter_map(|cell| cell.style().fg)
        .collect()
}
