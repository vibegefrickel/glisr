//! The pictures in the terminal: the icons and the map of the Routes tab. `IconPicture` renders
//! an icon on the draw thread, so glisr needs no decode task. A task of the Routes tab draws the
//! map, and the session inserts it. The Kitty store of tuilibr holds the copies and their
//! placements. The tabs share one cache, so the Kitty ids never collide.

#[cfg(test)]
mod tests;

use std::{io, time::Instant};

use ratatui::layout::Rect;
use tuilibr::{
    frame::CellSize,
    icons::{Icon, IconKey, IconPicture, Look},
    pictures::{
        kitty::{
            answers::Answer,
            protocol::Crop,
            store::{AnswerNote, PictureStore},
        },
        shape::copies::Bitmap,
    },
    terminal::{Palette, start::Start},
};

/// The key of a picture in the store.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum PictureKey {
    Icon(IconKey),
    /// The one map picture. A new map replaces the old one, so the store holds one map at most.
    Map,
}

impl From<IconKey> for PictureKey {
    fn from(key: IconKey) -> Self {
        Self::Icon(key)
    }
}

/// The rendered icon copies and the map, their Kitty ids and their placements in the frame that
/// glisr draws.
#[derive(Debug)]
pub(crate) struct PictureCache {
    cell: CellSize,
    palette: Palette,
    shows_pictures: bool,
    store: PictureStore<PictureKey>,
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
    pub(crate) const fn store(&mut self) -> &mut PictureStore<PictureKey> {
        &mut self.store
    }

    /// The icon adapter for `icon` in `look`.
    pub(crate) fn icon(&mut self, icon: Icon, look: Look) -> IconPicture<'_, PictureKey> {
        IconPicture::new(&mut self.store, self.cell, self.palette, icon, look)
            .with_pictures(self.shows_pictures)
    }

    /// Keeps a new map picture. The old map leaves the store and the terminal.
    pub(crate) fn insert_map(&mut self, bitmap: Bitmap) {
        self.store.insert(PictureKey::Map, bitmap);
    }

    /// Places the part `crop` of the map picture on `cells`, under the cells, so the popup of a
    /// POI with its ground covers it. A new crop sends no new pixels. `false` when the store has
    /// no map.
    pub(crate) fn place_map(&mut self, cells: Rect, crop: Crop) -> bool {
        if self.store.get(&PictureKey::Map).is_none() {
            return false;
        }
        self.store.place_crop_under(&PictureKey::Map, cells, crop);
        true
    }

    /// Sends the placements of the drawn frame after `terminal.draw`.
    pub(crate) fn flush(&mut self, out: &mut impl io::Write) -> io::Result<()> {
        self.store.flush(out)
    }

    /// An overlay box with the ground of the terminal covers a part of the screen, so each
    /// picture of the frame goes under the cells and shows beside the box. Without the ground of
    /// the terminal, the frame places no picture.
    pub(crate) fn cover(&mut self) {
        self.store.cover();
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

    /// The terminal lost a picture too often, so the store holds it back until this time. The
    /// loop wakes then and draws, because the next flush sends the picture again.
    pub(crate) fn next_held_release(&self) -> Option<Instant> {
        self.store.next_held_release()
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

    /// The icon copies and their cells in the frame that the TUI draws now, for the draw tests.
    #[cfg(test)]
    pub(crate) fn placed(&self) -> Vec<(IconKey, Rect)> {
        self.store
            .placed()
            .into_iter()
            .filter_map(|(key, cells)| match key {
                PictureKey::Icon(key) => Some((key, cells)),
                PictureKey::Map => None,
            })
            .collect()
    }

    /// The cells of the map in the frame that the TUI draws now, for the draw tests.
    #[cfg(test)]
    pub(crate) fn placed_map(&self) -> Option<Rect> {
        self.store
            .placed()
            .into_iter()
            .find_map(|(key, cells)| (key == PictureKey::Map).then_some(cells))
    }
}
