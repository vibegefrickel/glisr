//! The colours of the categories of a list and the block style of the headings. The ANSI
//! palette of a terminal theme gives two or three blue tones that look alike in a chart. For this
//! reason, the categories take ten fixed colours with distinct hues, light enough for black text.

use ratatui::style::{Color, Modifier, Style};

use crate::model::ListKind;

/// The colour slots of the categories, in the order that a list uses them. Two neighbours never
/// share a hue family: blue, orange, green, pink, yellow, teal, red, violet, lime, tan.
const SLOTS: [Color; 10] = [
    Color::Rgb(0x5d, 0xa5, 0xf0),
    Color::Rgb(0xf2, 0x9e, 0x4c),
    Color::Rgb(0x6c, 0xc4, 0x6c),
    Color::Rgb(0xe8, 0x80, 0xc0),
    Color::Rgb(0xee, 0xd8, 0x5a),
    Color::Rgb(0x4c, 0xc9, 0xc0),
    Color::Rgb(0xea, 0x6a, 0x6a),
    Color::Rgb(0xa9, 0x8b, 0xf0),
    Color::Rgb(0xb5, 0xd9, 0x5a),
    Color::Rgb(0xd4, 0xa8, 0x7a),
];

/// The colour of the category at `position` in its list. A list with more categories than slots
/// starts again at the first slot.
pub(crate) const fn category_color(position: usize) -> Color {
    SLOTS[position % SLOTS.len()]
}

/// The ground of the icons of the fixed entries `Closet` and `Lists`. Grey is no colour of a
/// kind, so a fixed entry never looks like a list.
pub(crate) const FIXED_ENTRY: Color = Color::Gray;

/// The colour of the icon of a list kind: a fixed ANSI colour per kind. The seasons take the
/// colour of their season, and two kinds next to each other in the picker never share a colour.
pub(crate) const fn kind_color(kind: ListKind) -> Color {
    match kind {
        ListKind::Spring => Color::Green,
        ListKind::Summer => Color::Yellow,
        ListKind::Autumn => Color::Red,
        ListKind::Winter => Color::Cyan,
        ListKind::Gear => Color::Blue,
        ListKind::Kitchen => Color::LightYellow,
        ListKind::Repair => Color::Magenta,
        ListKind::FirstAid => Color::LightRed,
        ListKind::Clothing => Color::LightMagenta,
        ListKind::Bike => Color::LightCyan,
        ListKind::Hike => Color::LightGreen,
        ListKind::Fastpack => Color::LightBlue,
    }
}

/// The heading of a category of a list: the colour of the category as the ground, the black of
/// the terminal palette as the text.
pub(crate) const fn category_heading(color: Color) -> Style {
    Style::new()
        .fg(Color::Black)
        .bg(color)
        .add_modifier(Modifier::BOLD)
}

/// The heading of the closet and of the lists table: one neutral colour for every heading.
pub(crate) const fn neutral_heading() -> Style {
    Style::new()
        .fg(Color::White)
        .bg(Color::DarkGray)
        .add_modifier(Modifier::BOLD)
}

/// The neutral heading in the pane without the focus: light grey instead of white, so the heading
/// stays calmer than the focused one. The pane dim would make the white text unreadable.
pub(crate) const fn unfocused_heading() -> Style {
    Style::new()
        .fg(Color::Gray)
        .bg(Color::DarkGray)
        .add_modifier(Modifier::BOLD)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_categories_take_the_slots_in_order() {
        let colors: Vec<Color> = (0..10).map(category_color).collect();
        assert_eq!(colors, SLOTS);
        assert_eq!(category_color(0), Color::Rgb(0x5d, 0xa5, 0xf0));
    }

    #[test]
    fn a_long_list_starts_again_at_the_first_slot() {
        assert_eq!(category_color(10), category_color(0));
        assert_eq!(category_color(23), category_color(3));
    }

    #[test]
    fn the_slots_are_distinct() {
        let mut colors: Vec<String> = SLOTS.iter().map(ToString::to_string).collect();
        colors.sort();
        colors.dedup();
        assert_eq!(colors.len(), SLOTS.len());
    }

    #[test]
    fn the_seasons_take_their_colour_and_neighbour_kinds_differ() {
        assert_eq!(kind_color(ListKind::Spring), Color::Green);
        assert_eq!(kind_color(ListKind::Summer), Color::Yellow);
        assert_eq!(kind_color(ListKind::Autumn), Color::Red);
        assert_eq!(kind_color(ListKind::Winter), Color::Cyan);
        assert_eq!(kind_color(ListKind::Gear), Color::Blue);
        for pair in ListKind::ALL.windows(2) {
            assert_ne!(kind_color(pair[0]), kind_color(pair[1]), "{pair:?}");
        }
        let mut colors: Vec<String> = ListKind::ALL
            .iter()
            .map(|kind| kind_color(*kind).to_string())
            .collect();
        colors.sort();
        colors.dedup();
        assert_eq!(colors.len(), ListKind::ALL.len());
    }

    #[test]
    fn a_heading_is_a_bold_block_with_dark_text() {
        let heading = category_heading(Color::Cyan);
        assert_eq!(heading.bg, Some(Color::Cyan));
        assert_eq!(heading.fg, Some(Color::Black));
        assert!(heading.add_modifier.contains(Modifier::BOLD));
        let neutral = neutral_heading();
        assert_eq!(neutral.bg, Some(Color::DarkGray));
        assert_eq!(neutral.fg, Some(Color::White));
        assert!(neutral.add_modifier.contains(Modifier::BOLD));
    }
}
