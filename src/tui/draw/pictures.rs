//! glisr shows no pictures. `frame::draw_entry` asks for a picture box anyway, so this module
//! gives one that is never there. If a second app needs it, it moves to tuilibr.

use ratatui::layout::Rect;

use crate::tui::frame::{CellSize, Pictures, Shade};

/// The cell of a common terminal font, 1:2. The frame only reads it for a picture box, and
/// glisr has none.
const CELL: CellSize = CellSize {
    width: 8,
    height: 16,
};

/// A picture source without pictures. The entries then give the whole width to the text.
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct NoPictures;

impl Pictures for NoPictures {
    fn size(&mut self, _shade: Shade, _columns: u16, _rows: u16) -> Option<(u16, u16)> {
        None
    }

    fn place(&mut self, _shade: Shade, _cells: Rect) -> bool {
        false
    }

    fn stand_in_size(&mut self, _shade: Shade, _columns: u16, _rows: u16) -> Option<(u16, u16)> {
        None
    }

    fn place_stand_in(&mut self, _shade: Shade, _cells: Rect) {}

    fn cell_size(&self) -> CellSize {
        CELL
    }

    fn shows_pictures(&self) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_pictures_has_no_picture_and_no_stand_in() {
        let mut pictures = NoPictures;
        assert!(!pictures.shows_pictures());
        assert_eq!(pictures.size(Shade::Bright, 4, 2), None);
        assert!(!pictures.place(Shade::Dimmed, Rect::new(0, 0, 4, 2)));
        assert_eq!(pictures.stand_in_size(Shade::Header, 4, 2), None);
        pictures.place_stand_in(Shade::Bright, Rect::new(0, 0, 4, 2));
        assert_eq!(pictures.cell_size(), CELL);
    }
}
