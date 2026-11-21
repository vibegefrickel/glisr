//! `KindIcon`: the icon of an entry or of the header in its picture box. glisr shows no pictures
//! yet, so the glyph of the kind takes the place of the stand-in. Step 6 of the icon plan of
//! tuilibr replaces the glyph with the Phosphor picture.

use ratatui::{buffer::Buffer, layout::Rect, style::Color};

use crate::{
    model::ListKind,
    tui::{
        colors::kind_color,
        format::{CLOSET, LISTS, kind_glyph},
        frame::{CellSize, Pictures, Shade},
    },
};

/// The cells of one glyph: the glyph and one empty cell, because many terminals draw a Nerd Font
/// glyph wider than the 1 cell of `unicode-width`.
pub(super) const GLYPH_SLOT: u16 = 2;

/// A square cell, so the picture box of an entry (2 rows) is one glyph slot wide. The text of the
/// entry starts one column after it.
const SQUARE_CELL: CellSize = CellSize {
    width: 1,
    height: 1,
};

/// The icon of one entry or header. `draw_entry` or `draw_header` asks for the stand-in, the
/// adapter keeps its cells, and `write` puts the glyph there after the draw, because the trait
/// has no buffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct KindIcon {
    glyph: char,
    color: Color,
    stand_in: Option<Rect>,
}

impl KindIcon {
    /// The icon of a list kind, in the colour of the kind.
    pub(super) const fn of_kind(kind: ListKind) -> Self {
        Self::new(kind_glyph(kind), kind_color(kind))
    }

    /// The icon of the closet, in the colour of the text.
    pub(super) const fn closet() -> Self {
        Self::new(CLOSET, Color::Reset)
    }

    /// The icon of the lists table, in the colour of the text.
    pub(super) const fn lists() -> Self {
        Self::new(LISTS, Color::Reset)
    }

    const fn new(glyph: char, color: Color) -> Self {
        Self {
            glyph,
            color,
            stand_in: None,
        }
    }

    /// Writes the glyph into the first cell of the stand-in and leaves the second cell empty.
    pub(super) fn write(&self, buffer: &mut Buffer) {
        let Some(cells) = self.stand_in else {
            return;
        };
        if cells.is_empty() || !buffer.area.contains(cells.as_position()) {
            return;
        }
        buffer[(cells.x, cells.y)]
            .set_char(self.glyph)
            .set_fg(self.color);
        if cells.width > 1 && cells.x + 1 < buffer.area.right() {
            buffer[(cells.x + 1, cells.y)].set_char(' ');
        }
    }
}

impl Pictures for KindIcon {
    /// No picture yet: the frame always asks for the stand-in.
    fn size(&mut self, _shade: Shade, _columns: u16, _rows: u16) -> Option<(u16, u16)> {
        None
    }

    fn place(&mut self, _shade: Shade, _cells: Rect) -> bool {
        false
    }

    /// One row of one glyph slot, in the middle of the box.
    fn stand_in_size(&mut self, _shade: Shade, columns: u16, rows: u16) -> Option<(u16, u16)> {
        (columns > 0 && rows > 0).then(|| (GLYPH_SLOT.min(columns), 1))
    }

    fn place_stand_in(&mut self, _shade: Shade, cells: Rect) {
        self.stand_in = Some(cells);
    }

    fn cell_size(&self) -> CellSize {
        SQUARE_CELL
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stand_in_is_one_glyph_slot_and_there_is_no_picture() {
        let mut icon = KindIcon::of_kind(ListKind::Winter);
        assert!(icon.shows_pictures());
        assert_eq!(icon.size(Shade::Bright, 4, 2), None);
        assert!(!icon.place(Shade::Bright, Rect::new(0, 0, 2, 2)));
        assert_eq!(icon.stand_in_size(Shade::Bright, 4, 2), Some((2, 1)));
        assert_eq!(icon.stand_in_size(Shade::Header, 1, 4), Some((1, 1)));
        assert_eq!(icon.stand_in_size(Shade::Bright, 0, 2), None);
        assert_eq!(icon.cell_size(), SQUARE_CELL);
    }

    #[test]
    fn write_puts_the_glyph_in_its_colour_and_frees_the_next_cell() {
        let mut buffer = Buffer::filled(Rect::new(0, 0, 4, 2), ratatui::buffer::Cell::new("x"));
        let mut icon = KindIcon::of_kind(ListKind::Summer);
        icon.write(&mut buffer);
        assert_eq!(buffer[(0, 0)].symbol(), "x", "no stand-in, no glyph");
        icon.place_stand_in(Shade::Bright, Rect::new(1, 1, 2, 1));
        icon.write(&mut buffer);
        assert_eq!(buffer[(1, 1)].symbol(), "\u{f0599}");
        assert_eq!(buffer[(1, 1)].fg, Color::Yellow);
        assert_eq!(buffer[(2, 1)].symbol(), " ");
        assert_eq!(buffer[(3, 1)].symbol(), "x");
    }

    #[test]
    fn write_skips_a_stand_in_outside_the_buffer() {
        let mut buffer = Buffer::empty(Rect::new(0, 0, 2, 1));
        let mut icon = KindIcon::closet();
        icon.place_stand_in(Shade::Bright, Rect::new(5, 5, 2, 1));
        icon.write(&mut buffer);
        icon.place_stand_in(Shade::Bright, Rect::new(1, 0, 2, 1));
        icon.write(&mut buffer);
        assert_eq!(buffer[(1, 0)].symbol(), "\u{f0f90}");
        assert_eq!(buffer[(1, 0)].fg, Color::Reset);
        assert_eq!(KindIcon::lists().glyph, '\u{f0279}');
    }
}
