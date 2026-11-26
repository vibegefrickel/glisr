//! `KindIcon`: the Phosphor icon of a list kind or of a fixed entry in its picture box.

use tuilibr::icons::{IconPicture, Look};

use crate::{
    model::ListKind,
    tui::gear::{
        colors::{FIXED_ENTRY, kind_color},
        format::{CLOSET, LISTS, kind_icon},
        pictures::{PictureCache, PictureKey},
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

    /// The icon of the closet, on the grey of the fixed entries.
    pub(super) const fn closet() -> Self {
        Self::Closet
    }

    /// The icon of the lists table, on the grey of the fixed entries.
    pub(super) const fn lists() -> Self {
        Self::Lists
    }

    /// The frame adapter for this entry or header.
    pub(super) fn picture(self, pictures: &mut PictureCache) -> IconPicture<'_, PictureKey> {
        match self {
            Self::List(kind) => pictures.icon(kind_icon(kind), Look::badge(kind_color(kind))),
            Self::Closet => pictures.icon(CLOSET, Look::badge(FIXED_ENTRY)),
            Self::Lists => pictures.icon(LISTS, Look::badge(FIXED_ENTRY)),
        }
    }
}

#[cfg(test)]
mod tests {
    use tuilibr::{
        frame::Glyph,
        icons::IconKey,
        terminal::{Palette, start::Start},
    };

    use super::*;
    use crate::tui::gear::frame::{CellSize, Pictures, Shade};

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
                palette: Palette::default(),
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
    fn the_fixed_entries_take_their_icons_on_grey() {
        for (entry, icon) in [(KindIcon::closet(), CLOSET), (KindIcon::lists(), LISTS)] {
            let mut pictures = PictureCache::new(Start::for_kitty(CELL), true);
            let glyph = {
                let mut picture = entry.picture(&mut pictures);
                assert!(picture.shows_pictures());
                assert_eq!(picture.size(Shade::Bright, 12, 2), Some((4, 2)));
                assert!(picture.place(Shade::Bright, ratatui::layout::Rect::new(1, 2, 4, 2)));
                picture.glyph(Shade::Bright)
            };
            assert_eq!(pictures.placed()[0].0.icon, icon);
            assert_eq!(pictures.placed()[0].0.look, Look::badge(FIXED_ENTRY));
            assert_eq!(
                glyph,
                Some(Glyph {
                    symbol: icon.glyph(),
                    color: FIXED_ENTRY,
                })
            );
        }
    }
}
