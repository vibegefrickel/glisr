//! The texts of the screen: the flag column, the counts and the measure names.

use crate::model::{Flags, Measure};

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
/// The star of a starred list, the plain character as the favorite of wettr.
pub(crate) const STAR: char = '★';
/// The cells of the flag column: six slots of 2 cells.
pub(crate) const FLAG_COLUMNS: usize = 12;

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tui::frame::display_width;

    #[test]
    fn the_flag_column_has_six_slots_of_two_cells() {
        let none = flag_column(Flags::default());
        assert_eq!(none, " ".repeat(FLAG_COLUMNS));
        let all = Flags {
            worn: true,
            consumable: true,
            partner: true,
            undecided: true,
            reweigh: true,
            luxury: true,
        };
        let column = flag_column(all);
        assert_eq!(column.chars().count(), FLAG_COLUMNS);
        assert_eq!(display_width(&column), FLAG_COLUMNS);
        let glyphs: Vec<char> = column.chars().step_by(2).collect();
        assert_eq!(
            glyphs,
            [WORN, CONSUMABLE, PARTNER, UNDECIDED, REWEIGH, LUXURY]
        );
    }

    #[test]
    fn an_unset_flag_leaves_its_slot_empty() {
        let column = flag_column(Flags {
            consumable: true,
            luxury: true,
            ..Flags::default()
        });
        assert_eq!(column, format!("  {CONSUMABLE}       {LUXURY} "));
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
