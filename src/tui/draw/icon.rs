//! `KindIcon`: the Phosphor icon of a list kind in its picture box. The fixed entries keep their
//! glyphs because the shared icon set of tuilibr has no icon for a closet or a lists table.

use ratatui::style::Color;
use tuilibr::icons::{IconKey, IconPicture, Look};

use crate::{
    model::ListKind,
    tui::{
        colors::kind_color,
        format::{CLOSET, LISTS, kind_icon},
        pictures::PictureCache,
    },
};

/// The icon of one entry or header. The picture borrows the store only during the draw, so the
/// header can own this small description with its texts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum KindIcon {
    List(ListKind),
    Closet,
    Lists,
}

impl KindIcon {
    /// The icon of a list kind, in the colour of the kind.
    pub(super) const fn of_kind(kind: ListKind) -> Self {
        Self::List(kind)
    }

    /// The glyph of the closet, in the colour of the text.
    pub(super) const fn closet() -> Self {
        Self::Closet
    }

    /// The glyph of the lists table, in the colour of the text.
    pub(super) const fn lists() -> Self {
        Self::Lists
    }

    /// The frame adapter for this entry or header.
    pub(super) fn picture(self, pictures: &mut PictureCache) -> IconPicture<'_, IconKey> {
        match self {
            Self::List(kind) => pictures.icon(kind_icon(kind), Look::badge(kind_color(kind))),
            Self::Closet => pictures.glyph(CLOSET, Color::Reset),
            Self::Lists => pictures.glyph(LISTS, Color::Reset),
        }
    }
}

#[cfg(test)]
mod tests {
    use tuilibr::{frame::Glyph, terminal::start::Start};

    use super::*;
    use crate::tui::frame::{CellSize, Pictures, Shade};

    const CELL: CellSize = CellSize {
        width: 8,
        height: 16,
    };

    #[test]
    fn every_kind_takes_its_icon_look_and_glyph() {
        for kind in ListKind::ALL {
            let mut pictures = PictureCache::new(Start::for_kitty(CELL), true);
            let icon = kind_icon(kind);
            let glyph = {
                let mut picture = KindIcon::of_kind(kind).picture(&mut pictures);
                assert_eq!(picture.size(Shade::Bright, 12, 2), Some((4, 2)));
                assert!(picture.place(Shade::Bright, ratatui::layout::Rect::new(1, 2, 4, 2)));
                picture.glyph(Shade::Bright)
            };
            let key = IconKey {
                icon,
                look: Look::badge(kind_color(kind)),
                size: (32, 32),
                dimmed: false,
            };
            assert_eq!(
                pictures.placed(),
                [(key, ratatui::layout::Rect::new(1, 2, 4, 2))]
            );
            assert_eq!(
                glyph,
                Some(Glyph {
                    symbol: icon.glyph(),
                    color: kind_color(kind),
                })
            );
        }
    }

    #[test]
    fn the_fixed_entries_keep_their_glyphs_with_kitty() {
        for (icon, glyph) in [(KindIcon::closet(), CLOSET), (KindIcon::lists(), LISTS)] {
            let mut pictures = PictureCache::new(Start::for_kitty(CELL), true);
            let mut picture = icon.picture(&mut pictures);
            assert!(!picture.shows_pictures());
            assert_eq!(
                picture.glyph(Shade::Bright),
                Some(Glyph {
                    symbol: glyph,
                    color: Color::Reset,
                })
            );
        }
    }
}
