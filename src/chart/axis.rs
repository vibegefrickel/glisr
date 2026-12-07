//! The rows under the charts: one icon, one wind and one hour for each slot of 1, 2, 3 or 6
//! hours. Each text starts at the first column of its slot. The elevation profile of the Routes
//! tab has a distance axis: a base line with ticks and the km under it.

use std::ops::Range;

use super::column_of;
use tuilibr::cells;

/// The slot sizes in hours, the shortest first.
const SIZES: [usize; 4] = [1, 2, 3, 6];

/// The fewest columns of a slot, so an icon and the gap after it fit.
const SLOT_COLUMNS: usize = 4;

/// The steps of the distance labels in km, the smallest first.
const DISTANCE_STEPS: [u32; 10] = [1, 2, 5, 10, 20, 50, 100, 200, 500, 1000];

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
            write(&mut cells, column, text.chars().take(shown));
        }
        cells.into_iter().collect()
    }
}

/// Writes `text` into `cells` from `column` on. The characters past the end drop.
fn write(cells: &mut [char], column: usize, text: impl Iterator<Item = char>) {
    for (cell, character) in cells.iter_mut().skip(column).zip(text) {
        *cell = character;
    }
}

/// One label of the distance axis: the column of its tick, the column of its first character
/// and its text.
struct Label {
    tick: usize,
    at: usize,
    text: String,
}

impl Label {
    /// The column after the text.
    fn end(&self) -> usize {
        self.at + self.text.chars().count()
    }

    /// A label keeps a free cell to each label of `taken` and stays in `width` columns.
    fn fits(&self, taken: &[Range<usize>], width: usize) -> bool {
        self.end() <= width
            && taken
                .iter()
                .all(|other| self.end() < other.start || self.at > other.end)
    }
}

/// The column of `metres` on a curve of `width` columns from `first_m` to `last_m`: the column
/// of its sample on a braille curve with two samples per column. The ticks and the marker of the
/// profile share this rule. `width` and the length are above 0.
pub(crate) fn distance_column(width: usize, (first_m, last_m): (f64, f64), metres: f64) -> usize {
    let dot = ((metres - first_m) / (last_m - first_m) * (width * 2 - 1) as f64).round();
    (cells::trunc_to_usize(dot.max(0.0)) / 2).min(width - 1)
}

/// The distance axis of a curve of `width` columns from `first_m` to `last_m` along a track:
/// the base line with a tick at each label, and the labels under it. The start and the end
/// come first, the end right-aligned with its unit: `0` and `23.4 km`. Between them come the
/// multiples of the smallest step of `DISTANCE_STEPS` whose labels keep a free cell between
/// them. A label that touches a label placed before it drops, and its tick stays. The column of a
/// distance is the column of its sample on a braille curve with two samples per column.
pub(crate) fn distance_rows(width: usize, (first_m, last_m): (f64, f64)) -> (String, String) {
    let length = last_m - first_m;
    if width == 0 || length <= 0.0 {
        return (String::new(), String::new());
    }
    let column = |metres: f64| distance_column(width, (first_m, last_m), metres);
    let start = if first_m < 50.0 {
        "0".to_owned()
    } else {
        format!("{:.1}", first_m / 1000.0)
    };
    let end = format!("{:.1} km", last_m / 1000.0);
    let inside = |step: u32| {
        let step_m = f64::from(step) * 1000.0;
        let first = cells::trunc_to_i64((first_m / step_m).floor()) + 1;
        (first..)
            .map(move |multiple| multiple as f64 * step_m)
            .take_while(move |&metres| metres < last_m)
            .map(move |metres| Label {
                tick: column(metres),
                at: column(metres),
                text: (cells::trunc_to_i64(metres / 1000.0)).to_string(),
            })
    };
    let ends = [
        Label {
            tick: 0,
            at: 0,
            text: start,
        },
        Label {
            tick: width - 1,
            at: width.saturating_sub(end.chars().count()),
            text: end,
        },
    ];
    let spaced = |step: u32| {
        let mut previous = ends[0].end();
        inside(step).all(|label| {
            let free = label.at > previous;
            previous = label.end();
            free
        })
    };
    let step = DISTANCE_STEPS
        .into_iter()
        .find(|&step| spaced(step))
        .unwrap_or(DISTANCE_STEPS[DISTANCE_STEPS.len() - 1]);
    let mut base = vec!['─'; width];
    let mut texts = vec![' '; width];
    let mut taken: Vec<Range<usize>> = Vec::new();
    for label in ends.into_iter().chain(inside(step)) {
        base[label.tick] = '┬';
        if label.fits(&taken, width) {
            write(&mut texts, label.at, label.text.chars());
            taken.push(label.at..label.end());
        }
    }
    (base.into_iter().collect(), texts.into_iter().collect())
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

    /// A row of `width` cells with each text at its column.
    fn placed(width: usize, texts: &[(usize, &str)]) -> String {
        let mut cells = vec![' '; width];
        for &(column, text) in texts {
            write(&mut cells, column, text.chars());
        }
        cells.into_iter().collect()
    }

    #[test]
    fn a_short_track_labels_each_km_and_drops_the_one_at_the_end() {
        let (base, labels) = distance_rows(40, (0.0, 3400.0));
        let line = |count| "─".repeat(count);
        assert_eq!(
            base,
            format!("┬{}┬{}┬{}┬{}┬", line(10), line(11), line(11), line(3))
        );
        // The label 3 touches the end, so it drops, and its tick stays.
        assert_eq!(
            labels,
            placed(40, &[(0, "0"), (11, "1"), (23, "2"), (34, "3.4 km")])
        );
    }

    #[test]
    fn a_long_track_takes_a_larger_step() {
        let (base, labels) = distance_rows(40, (0.0, 123_400.0));
        assert_eq!(
            labels,
            placed(
                40,
                &[
                    (0, "0"),
                    (6, "20"),
                    (13, "40"),
                    (19, "60"),
                    (25, "80"),
                    (32, "123.4 km")
                ]
            )
        );
        assert_eq!(base.matches('┬').count(), 8);
    }

    #[test]
    fn a_very_long_track_on_a_narrow_axis_keeps_the_largest_step() {
        let (base, labels) = distance_rows(12, (0.0, 1_000_000.0));
        assert_eq!(labels, placed(12, &[(0, "0"), (3, "1000.0 km")]));
        assert_eq!(base.chars().count(), 12);
    }

    #[test]
    fn a_track_of_thousands_of_km_gets_a_step_of_hundreds() {
        // Before, the largest step was 100 km: a tick each 3 columns, and half the labels dropped.
        let (base, labels) = distance_rows(100, (0.0, 3_193_000.0));
        assert_eq!(base.matches('┬').count(), 17, "{base}");
        for label in ["200", "1000", "2600", "3193.0 km"] {
            assert!(labels.contains(label), "{labels}");
        }
    }

    #[test]
    fn a_profile_that_starts_later_labels_its_first_km() {
        let (_, labels) = distance_rows(30, (2500.0, 6000.0));
        assert_eq!(
            labels,
            placed(
                30,
                &[(0, "2.5"), (4, "3"), (12, "4"), (21, "5"), (24, "6.0 km")]
            )
        );
    }

    #[test]
    fn an_axis_without_room_or_distance_is_empty_and_a_narrow_one_drops_the_end() {
        assert_eq!(
            distance_rows(0, (0.0, 1000.0)),
            (String::new(), String::new())
        );
        assert_eq!(
            distance_rows(10, (500.0, 500.0)),
            (String::new(), String::new())
        );
        // The end does not fit, so it drops, and the label 10 takes its place.
        let (base, labels) = distance_rows(5, (0.0, 12_300.0));
        assert_eq!(labels, "0  10");
        assert_eq!(base.chars().count(), 5);
    }
}
