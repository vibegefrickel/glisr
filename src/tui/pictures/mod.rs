//! The icon pictures in the terminal. `IconPicture` renders an icon on the draw thread, so glisr
//! needs no decode task. The Kitty store of tuilibr holds the copies and their placements. The
//! tabs share one cache.

#[cfg(test)]
mod tests;

use std::io;

#[cfg(test)]
use ratatui::layout::Rect;
use tuilibr::{
    frame::CellSize,
    icons::{Icon, IconKey, IconPicture, Look},
    pictures::kitty::{
        answers::Answer,
        store::{AnswerNote, PictureStore},
    },
    terminal::{Palette, start::Start},
};

/// The rendered icon copies, their Kitty ids and their placements in the frame that glisr draws.
#[derive(Debug)]
pub(crate) struct PictureCache {
    cell: CellSize,
    palette: Palette,
    shows_pictures: bool,
    store: PictureStore<IconKey>,
}

impl PictureCache {
    /// `enabled` is the config key `pictures`. With `enabled == false`, or without the Kitty
    /// graphics protocol, the frame shows a glyph. Placements ask the terminal for errors so a lost
    /// picture goes out again.
    pub(crate) fn new(terminal: Start, enabled: bool) -> Self {
        let shows_pictures = enabled && terminal.shows_pictures();
        Self {
            cell: terminal.cell,
            palette: terminal.palette,
            shows_pictures,
            store: PictureStore::new(terminal.backend, shows_pictures),
        }
    }

    /// Whether the TUI draws pictures at all.
    pub(crate) const fn shows_pictures(&self) -> bool {
        self.shows_pictures
    }

    /// The pixel size of one terminal cell, so the TUI can size a square box.
    pub(crate) const fn cell_size(&self) -> CellSize {
        self.cell
    }

    /// The terminal palette, so the icon tints follow the theme.
    pub(crate) const fn palette(&self) -> Palette {
        self.palette
    }

    /// The shared store, for the synchronous render of `IconPicture`.
    pub(crate) const fn store(&mut self) -> &mut PictureStore<IconKey> {
        &mut self.store
    }

    /// The icon adapter for `icon` in `look`.
    pub(crate) fn icon(&mut self, icon: Icon, look: Look) -> IconPicture<'_, IconKey> {
        IconPicture::new(&mut self.store, self.cell, self.palette, icon, look)
            .with_pictures(self.shows_pictures)
    }

    /// Sends the placements of the drawn frame after `terminal.draw`.
    pub(crate) fn flush(&mut self, out: &mut impl io::Write) -> io::Result<()> {
        self.store.flush(out)
    }

    /// An overlay covers the screen, so the frame places no picture.
    pub(crate) fn hide(&mut self) {
        self.store.hide();
    }

    /// A resize clears the screen. The next flush sends every picture again.
    pub(crate) fn resized(&mut self, columns: u16, rows: u16) {
        self.store.resized(columns, rows);
    }

    /// The editor of Ctrl-G drew over the screen. The next flush sends and places every picture
    /// again.
    pub(crate) fn cleared(&mut self) {
        self.store.cleared();
    }

    /// A focus gain sends the pixels again because another app can drop the stored pictures.
    pub(crate) fn focus_gained(&mut self) {
        self.store.focus_gained();
    }

    /// The byte cap of one flush left pictures for a later flush, so the TUI must draw again.
    pub(crate) fn has_waiting(&self) -> bool {
        self.store.has_waiting()
    }

    /// The terminal lost a picture, so the TUI must draw again.
    pub(crate) const fn has_lost(&self) -> bool {
        self.store.has_lost()
    }

    /// Handles an answer from the terminal and logs a refusal only when its text changes.
    pub(crate) fn answer(&mut self, answer: &Answer) {
        match self.store.answer(answer) {
            AnswerNote::Lost => tracing::debug!(id = answer.id, "the terminal lost a picture"),
            AnswerNote::NewRefusal => tracing::warn!(
                id = answer.id,
                error = answer.error,
                "the terminal refused a picture"
            ),
            AnswerNote::SameRefusal | AnswerNote::Ignored => {}
        }
    }

    /// Deletes every picture before the next program inherits the terminal.
    pub(crate) fn delete_all(&mut self, out: &mut impl io::Write) -> io::Result<()> {
        self.store.delete_all(out)
    }

    /// The copies and their cells in the frame that the TUI draws now, for the draw tests.
    #[cfg(test)]
    pub(crate) fn placed(&self) -> Vec<(IconKey, Rect)> {
        self.store.placed()
    }
}
