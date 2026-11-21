//! The colours of the categories of a list and the block style of the headings. The slots are the
//! twelve chromatic ANSI colours in the order of agendr. agendr gives red and green last, because
//! red marks today and green the enabled calendars, so glisr keeps that order.

use ratatui::style::{Color, Modifier, Style};

/// The colour slots of the categories, in the order that a list uses them.
const SLOTS: [Color; 12] = [
    Color::Blue,
    Color::Magenta,
    Color::Cyan,
    Color::Yellow,
    Color::LightBlue,
    Color::LightMagenta,
    Color::LightCyan,
    Color::LightYellow,
    Color::Green,
    Color::LightGreen,
    Color::Red,
    Color::LightRed,
];

/// The colour of the category at `position` in its list. A list with more categories than slots
/// starts again at the first slot.
pub(crate) const fn category_color(position: usize) -> Color {
    SLOTS[position % SLOTS.len()]
}

/// The heading of a category of a list: the colour of the category as the ground, the black of
/// the palette (slot 0) as the text.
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_categories_take_the_slots_in_the_order_of_agendr() {
        let colors: Vec<Color> = (0..12).map(category_color).collect();
        assert_eq!(colors, SLOTS);
        assert_eq!(category_color(0), Color::Blue);
        assert_eq!(category_color(9), Color::LightGreen);
        assert_eq!(category_color(11), Color::LightRed);
    }

    #[test]
    fn a_long_list_starts_again_at_the_first_slot() {
        assert_eq!(category_color(12), Color::Blue);
        assert_eq!(category_color(13), Color::Magenta);
        assert_eq!(category_color(25), Color::Magenta);
    }

    #[test]
    fn red_and_green_come_last() {
        let last: Vec<Color> = (8..12).map(category_color).collect();
        assert_eq!(
            last,
            [Color::Green, Color::LightGreen, Color::Red, Color::LightRed]
        );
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
