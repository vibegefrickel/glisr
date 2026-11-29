//! The texts of the screen: the flag column, the counts, the measure names and the wrap of a
//! long text.

use tuilibr::icons::Icon;

use crate::{
    model::{Flags, ListKind, Measure},
    tui::gear::frame::display_width,
};

/// `md-tshirt_crew`, the flag `worn`.
pub(crate) const WORN: char = '\u{f0a7b}';
/// `md-food`, the flag `consumable`.
pub(crate) const CONSUMABLE: char = '\u{f025a}';
/// `md-account_multiple`, the flag `partner`.
pub(crate) const PARTNER: char = '\u{f000e}';
/// `md-help_circle_outline`, the flag `undecided`.
pub(crate) const UNDECIDED: char = '\u{f0625}';
/// `md-scale_balance`, the flag `reweigh`.
pub(crate) const REWEIGH: char = '\u{f05d1}';
/// `md-diamond_stone`, the flag `luxury`.
pub(crate) const LUXURY: char = '\u{f01c8}';
/// `md-flag_outline`, the flag `review`.
pub(crate) const REVIEW: char = '\u{f023d}';
/// `md-check`, the mark `packed`.
pub(crate) const PACKED: char = '\u{f012c}';
/// The Phosphor icon of the entry `Closet`. Its glyph is `md-hanger`.
pub(crate) const CLOSET: Icon = Icon::CoatHanger;
/// The Phosphor icon of the entry `Lists`. Its glyph is `md-format_list_checks`.
pub(crate) const LISTS: Icon = Icon::ListChecks;
/// The star of a starred list, the plain character as the star of a place.
pub(crate) const STAR: char = '★';
/// The cells of the flag column: eight slots of 2 cells, the seven flags and `packed`.
pub(crate) const FLAG_COLUMNS: usize = 16;

/// The flag column of a row: one slot of 2 cells per flag, the glyph and one empty cell. Many
/// terminals draw a Nerd Font glyph wider than the 1 cell of `unicode-width`, so no text starts
/// in the cell after it. An unset flag leaves its slot empty.
pub(crate) fn flag_column(flags: Flags) -> String {
    [
        (flags.worn, WORN),
        (flags.consumable, CONSUMABLE),
        (flags.partner, PARTNER),
        (flags.undecided, UNDECIDED),
        (flags.reweigh, REWEIGH),
        (flags.luxury, LUXURY),
        (flags.review, REVIEW),
        (flags.packed, PACKED),
    ]
    .into_iter()
    .map(|(set, glyph)| {
        if set {
            format!("{glyph} ")
        } else {
            "  ".to_owned()
        }
    })
    .collect()
}

/// The Phosphor icon of a list kind, from the icon list of the icon plan of tuilibr.
pub(crate) const fn kind_icon(kind: ListKind) -> Icon {
    match kind {
        ListKind::Spring => Icon::FlowerTulip,
        ListKind::Summer => Icon::Sun,
        ListKind::Autumn => Icon::Leaf,
        ListKind::Winter => Icon::Snowflake,
        ListKind::Gear => Icon::Backpack,
        ListKind::Kitchen => Icon::CookingPot,
        ListKind::Repair => Icon::Wrench,
        ListKind::FirstAid => Icon::FirstAidKit,
        ListKind::Clothing => Icon::TShirt,
        ListKind::Bike => Icon::Bicycle,
        ListKind::Hike => Icon::PersonSimpleHike,
        ListKind::Fastpack => Icon::PersonSimpleRun,
    }
}

/// The Nerd Font glyph of a list kind, for the picker and for a terminal without pictures.
pub(crate) const fn kind_glyph(kind: ListKind) -> char {
    kind_icon(kind).glyph()
}

/// A count with its noun, in the singular for 1: `1 row`, `9 rows`.
pub(crate) fn count(number: usize, singular: &str, plural: &str) -> String {
    if number == 1 {
        format!("1 {singular}")
    } else {
        format!("{number} {plural}")
    }
}

/// The name of a measure, for the hint and the bar.
pub(crate) const fn measure_name(measure: Measure) -> &'static str {
    match measure {
        Measure::Total => "total",
        Measure::Base => "base",
        Measure::Worn => "worn",
        Measure::Consumable => "consumable",
    }
}

/// `text` in rows of at most `width` cells. The line breaks of the text stay. A row breaks at a
/// space, and a word longer than a row breaks at the width. An empty text has no rows.
pub(crate) fn wrap(text: &str, width: usize) -> Vec<String> {
    let width = width.max(1);
    let mut rows = Vec::new();
    for line in text.trim_end().lines() {
        let mut row = String::new();
        for word in line.split_whitespace() {
            let gap = usize::from(!row.is_empty());
            if display_width(&row) + gap + display_width(word) <= width {
                if gap == 1 {
                    row.push(' ');
                }
                row.push_str(word);
                continue;
            }
            if !row.is_empty() {
                rows.push(std::mem::take(&mut row));
            }
            push_long_word(&mut rows, &mut row, word, width);
        }
        rows.push(row);
    }
    rows
}

/// Adds `word` to the empty `row`. A word wider than `width` fills full rows into `rows` first.
fn push_long_word(rows: &mut Vec<String>, row: &mut String, word: &str, width: usize) {
    for character in word.chars() {
        let cells = display_width(character.encode_utf8(&mut [0; 4]));
        if !row.is_empty() && display_width(row) + cells > width {
            rows.push(std::mem::take(row));
        }
        row.push(character);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrap_breaks_at_the_spaces_and_keeps_the_line_breaks() {
        assert_eq!(
            wrap("Three days on the ridge.\nWater at the hut.", 12),
            ["Three days", "on the", "ridge.", "Water at the", "hut."]
        );
        assert_eq!(wrap("Two\n\nparagraphs\n", 20), ["Two", "", "paragraphs"]);
    }

    #[test]
    fn wrap_breaks_a_long_word_at_the_width() {
        assert_eq!(wrap("a Wanderschuhe", 5), ["a", "Wande", "rschu", "he"]);
        assert_eq!(wrap("abc", 0), ["a", "b", "c"]);
    }

    #[test]
    fn the_trip_kinds_take_the_hike_bike_and_run_icons() {
        assert_eq!(kind_icon(ListKind::Hike), Icon::PersonSimpleHike);
        assert_eq!(kind_icon(ListKind::Bike), Icon::Bicycle);
        assert_eq!(kind_icon(ListKind::Fastpack), Icon::PersonSimpleRun);
        assert_eq!(kind_glyph(ListKind::Fastpack), '\u{F046E}');
    }

    #[test]
    fn an_empty_text_has_no_rows() {
        assert!(wrap("", 10).is_empty());
        assert!(wrap(" \n", 10).is_empty());
    }

    #[test]
    fn the_flag_column_has_eight_slots_of_two_cells() {
        let none = flag_column(Flags::default());
        assert_eq!(none, " ".repeat(FLAG_COLUMNS));
        let all = Flags {
            worn: true,
            consumable: true,
            partner: true,
            undecided: true,
            reweigh: true,
            luxury: true,
            review: true,
            packed: true,
        };
        let column = flag_column(all);
        assert_eq!(column.chars().count(), FLAG_COLUMNS);
        assert_eq!(display_width(&column), FLAG_COLUMNS);
        let glyphs: Vec<char> = column.chars().step_by(2).collect();
        assert_eq!(
            glyphs,
            [
                WORN, CONSUMABLE, PARTNER, UNDECIDED, REWEIGH, LUXURY, REVIEW, PACKED
            ]
        );
    }

    #[test]
    fn an_unset_flag_leaves_its_slot_empty() {
        let column = flag_column(Flags {
            consumable: true,
            luxury: true,
            ..Flags::default()
        });
        assert_eq!(column, format!("  {CONSUMABLE}       {LUXURY}     "));
        let review = flag_column(Flags {
            review: true,
            ..Flags::default()
        });
        assert_eq!(review, format!("{}{REVIEW}   ", " ".repeat(12)));
        let packed = flag_column(Flags {
            packed: true,
            ..Flags::default()
        });
        assert_eq!(packed, format!("{}{PACKED} ", " ".repeat(14)));
    }

    #[test]
    fn a_count_takes_the_plural_except_for_one() {
        assert_eq!(count(0, "row", "rows"), "0 rows");
        assert_eq!(count(1, "row", "rows"), "1 row");
        assert_eq!(count(7, "category", "categories"), "7 categories");
    }

    #[test]
    fn every_measure_has_a_name() {
        assert_eq!(measure_name(Measure::Total), "total");
        assert_eq!(measure_name(Measure::Base), "base");
        assert_eq!(measure_name(Measure::Worn), "worn");
        assert_eq!(measure_name(Measure::Consumable), "consumable");
    }
}
