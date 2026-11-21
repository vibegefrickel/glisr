//! The rows under the charts: one icon, one wind and one hour for each slot of 1, 2, 3 or 6
//! hours. Each text starts at the first column of its slot.

use std::ops::Range;

use super::column_of;
use tuilibr::cells;

/// The slot sizes in hours, the shortest first.
const SIZES: [usize; 4] = [1, 2, 3, 6];

/// The fewest columns of a slot, so an icon and the gap after it fit.
const SLOT_COLUMNS: usize = 4;

/// The arrows of the 8 wind directions, from north clockwise.
const ARROWS: [char; 8] = ['↑', '↗', '→', '↘', '↓', '↙', '←', '↖'];

/// The arrow points to where the wind goes, as in wttr.in. `from` is the direction that the
/// wind comes from, in degrees.
pub(crate) fn wind_arrow(from: u16) -> char {
    let towards = (u32::from(from) + 180) % 360;
    ARROWS[((towards * 2 + 45) / 90 % 8) as usize]
}

/// The slots of a chart: `steps` hours on `width` columns, `hours` hours in each slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Slots {
    width: usize,
    steps: usize,
    pub(crate) hours: usize,
}

impl Slots {
    /// Takes the shortest slot that gives each icon at least 4 columns. A chart that is too
    /// narrow for that takes the longest slot.
    pub(crate) fn new(width: usize, steps: usize) -> Self {
        let hours = SIZES
            .into_iter()
            .find(|&size| steps > 0 && width * size / steps >= SLOT_COLUMNS)
            .unwrap_or(SIZES[SIZES.len() - 1]);
        Self {
            width,
            steps,
            hours,
        }
    }

    /// The hours of each slot, as ranges into the hours of the day. The last slot can be
    /// shorter.
    pub(crate) fn ranges(self) -> impl Iterator<Item = Range<usize>> {
        (0..self.steps)
            .step_by(self.hours)
            .map(move |start| start..(start + self.hours).min(self.steps))
    }

    /// One glyph for each slot, each with the empty cell of its glyph slot.
    pub(crate) fn icon_row(self, glyphs: &[char]) -> String {
        self.row(glyphs.iter().map(|&glyph| format!("{glyph} ")))
    }

    /// The arrow and the speed in km/h for each slot: `↙22`. `from` is the direction that the
    /// wind comes from, the arrow points to where it goes.
    pub(crate) fn wind_row(self, winds: &[(f64, u16)]) -> String {
        self.row(winds.iter().map(|&(speed, from)| {
            format!("{}{}", wind_arrow(from), cells::trunc_to_i64(speed.round()))
        }))
    }

    /// The clock hour of each slot.
    pub(crate) fn hour_row(self, hours: &[i8]) -> String {
        self.row(hours.iter().map(ToString::to_string))
    }

    /// Writes each text at the first column of its slot. A text keeps one empty column before the
    /// next slot. If it does not fit, it keeps its first character only, and without room, nothing.
    fn row(self, texts: impl Iterator<Item = String>) -> String {
        let mut cells = vec![' '; self.width];
        for (hours, text) in self.ranges().zip(texts) {
            let column = column_of(hours.start, self.steps, self.width);
            let room = if hours.end < self.steps {
                column_of(hours.end, self.steps, self.width).saturating_sub(column + 1)
            } else {
                self.width.saturating_sub(column)
            };
            let count = text.chars().count();
            let shown = if count <= room { count } else { room.min(1) };
            for (cell, character) in cells.iter_mut().skip(column).zip(text.chars().take(shown)) {
                *cell = character;
            }
        }
        cells.into_iter().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_slot_is_the_shortest_that_gives_4_columns() {
        let hours = |width, steps| Slots::new(width, steps).hours;
        assert_eq!(hours(96, 24), 1);
        assert_eq!(hours(95, 24), 2);
        assert_eq!(hours(48, 24), 2);
        assert_eq!(hours(47, 24), 3);
        assert_eq!(hours(32, 24), 3);
        assert_eq!(hours(31, 24), 6);
        assert_eq!(hours(16, 24), 6);
        assert_eq!(hours(10, 24), 6);
        assert_eq!(hours(92, 23), 1);
        assert_eq!(hours(100, 25), 1);
        assert_eq!(hours(40, 0), 6);
    }

    #[test]
    fn the_slots_cover_the_day_and_the_last_one_can_be_shorter() {
        let ranges: Vec<_> = Slots::new(40, 23).ranges().collect();
        assert_eq!(ranges.len(), 8);
        assert_eq!(ranges[0], 0..3);
        assert_eq!(ranges[7], 21..23);
    }

    #[test]
    fn the_hour_row_puts_each_hour_on_its_slot() {
        let slots = Slots::new(24, 24);
        assert_eq!(slots.hour_row(&[0, 6, 12, 18]), "0     6     12    18    ");
        let slots = Slots::new(48, 24);
        assert_eq!(
            slots.hour_row(&[0, 2, 4, 6, 8, 10, 12, 14, 16, 18, 20, 22]),
            "0   2   4   6   8   10  12  14  16  18  20  22  "
        );
    }

    #[test]
    fn each_icon_takes_a_slot_of_two_cells() {
        let slots = Slots::new(16, 24);
        let row = slots.icon_row(&['\u{e30d}', '\u{e318}', '\u{e312}', '\u{e32b}']);
        assert_eq!(row, "\u{e30d}   \u{e318}   \u{e312}   \u{e32b}   ");
    }

    #[test]
    fn the_wind_arrow_points_to_where_the_wind_goes() {
        let slots = Slots::new(32, 8);
        let winds = [
            (5.0, 180),
            (10.0, 225),
            (15.0, 270),
            (20.0, 315),
            (25.0, 0),
            (30.0, 45),
            (35.0, 90),
            (40.4, 135),
        ];
        assert_eq!(slots.wind_row(&winds), "↑5  ↗10 →15 ↘20 ↓25 ↙30 ←35 ↖40 ");
    }

    #[test]
    fn a_text_without_room_keeps_its_first_character() {
        let slots = Slots::new(8, 2);
        assert_eq!(slots.wind_row(&[(120.0, 45), (130.0, 45)]), "↙   ↙130");
        let slots = Slots::new(5, 24);
        assert_eq!(slots.hour_row(&[0, 6, 12, 18]), "   18");
    }

    #[test]
    fn a_day_with_23_hours_spreads_its_slots_over_the_width() {
        let slots = Slots::new(46, 23);
        assert_eq!(slots.hours, 2);
        let hours: Vec<i8> = [
            0, 1, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23,
        ]
        .into_iter()
        .step_by(2)
        .collect();
        assert_eq!(
            slots.hour_row(&hours),
            "0   3   5   7   9   11  13  15  17  19  21  23"
        );
    }
}
