//! The Phosphor weather icon in the picture box of a place entry or of the header. Without
//! pictures, the frame shows the Weather Icons glyph of the condition in the same tint.

use ratatui::style::Color;
use tuilibr::{
    frame::Glyph,
    icons::{Icon, IconPicture, Look, Weight},
};

use crate::{
    meteo::codes::Condition,
    tui::pictures::{PictureCache, PictureKey},
};

/// The icon of one condition. `None` means no forecast yet: no picture and no glyph.
pub(super) fn weather_icon(
    pictures: &mut PictureCache,
    condition: Option<(Condition, bool)>,
) -> IconPicture<'_, PictureKey> {
    let (icon, tint, glyph) = condition.map_or(
        (Icon::Question, Color::Gray, None),
        |(condition, is_day)| {
            let (icon, tint) = condition.picture(is_day);
            (
                icon,
                tint,
                Some(Glyph {
                    symbol: condition.glyph(is_day),
                    color: tint,
                }),
            )
        },
    );
    let shows_pictures = glyph.is_some() && pictures.shows_pictures();
    let cell = pictures.cell_size();
    let palette = pictures.palette();
    IconPicture::new(
        pictures.store(),
        cell,
        palette,
        icon,
        Look::plain(Weight::Duotone, tint),
    )
    .with_pictures(shows_pictures)
    .with_glyph(glyph)
}
