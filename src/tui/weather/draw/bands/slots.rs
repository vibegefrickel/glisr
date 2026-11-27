//! The rows of slots in a band: the icons, the wind and the clock hours of the hour axis.

use std::ops::Range;

use ratatui::style::Style;

use super::{
    Band,
    rows::{Axis, Kind, Row},
};
use crate::{chart::axis::Slots, meteo::codes::condition, model::Hour};

impl Band<'_> {
    /// The icon of each slot, with the midnight lines. It sits between the curve and the bars,
    /// so the y-axis runs on through it.
    pub(super) fn icon_row(&self) -> Row {
        let row = self.slot_row(Kind::Free, |slots, hours| {
            slots.icon_row(&icons(slots, hours))
        });
        Row {
            axis: Axis::Line,
            ..row
        }
    }

    /// The wind of each slot, with the midnight lines, under the icons and on the y-axis.
    pub(super) fn wind_row(&self) -> Row {
        let row = self.slot_row(Kind::Free, |slots, hours| {
            slots.wind_row(&winds(slots, hours))
        });
        Row {
            axis: Axis::Line,
            ..row
        }
    }

    /// The clock hour of each slot, with the midnight lines.
    pub(super) fn axis_row(&self) -> Row {
        self.slot_row(Kind::Axis, |slots, hours| {
            let clock: Vec<i8> = slot_hours(slots, hours)
                .map(|hours| hours[0].time.hour())
                .collect();
            slots.hour_row(&clock)
        })
    }

    /// A row of slots. Each day has its own slots in its own columns, so a day of 23 or 25 hours
    /// keeps the midnight of the next day. `text` gives the text of one day. A text that touches
    /// the midnight line gives way, so no text runs into the line.
    fn slot_row(&self, kind: Kind, text: impl Fn(Slots, &[&Hour]) -> String) -> Row {
        let ends = self.starts.iter().skip(1).copied().chain([self.width]);
        let mut first = 0;
        let mut chart = Vec::with_capacity(self.width);
        for ((day, &start), end) in self.days.iter().zip(&self.starts).zip(ends) {
            let hours = &self.hours[first..first + day.hours.len()];
            first += day.hours.len();
            let mut cells: Vec<char> = text(Slots::new(end - start, hours.len()), hours)
                .chars()
                .collect();
            if end < self.width {
                clear_last_text(&mut cells);
            }
            chart.extend(cells);
        }
        let cells = self.separate(chart.into_iter().map(|character| (character, Style::new())));
        Row::text(kind, cells)
    }
}

/// Clears the text at the end of `cells`, if it reaches the last cell.
fn clear_last_text(cells: &mut [char]) {
    for cell in cells.iter_mut().rev().take_while(|cell| **cell != ' ') {
        *cell = ' ';
    }
}

/// The icon of each slot: the hour with the highest weather code, the most severe weather.
fn icons(slots: Slots, hours: &[&Hour]) -> Vec<char> {
    slot_hours(slots, hours)
        .filter_map(|hours| hours.iter().max_by_key(|hour| hour.weather_code))
        .map(|hour| condition(hour.weather_code).glyph(hour.is_day))
        .collect()
}

/// The strongest wind of each slot with its direction.
fn winds(slots: Slots, hours: &[&Hour]) -> Vec<(f64, u16)> {
    slot_hours(slots, hours)
        .filter_map(|hours| {
            hours
                .iter()
                .max_by(|one, other| one.wind_speed.total_cmp(&other.wind_speed))
        })
        .map(|hour| (hour.wind_speed, hour.wind_direction))
        .collect()
}

/// The hours of each slot of one day.
fn slot_hours<'h>(slots: Slots, hours: &'h [&'h Hour]) -> impl Iterator<Item = &'h [&'h Hour]> {
    slots
        .ranges()
        .filter_map(|range: Range<usize>| hours.get(range))
}
