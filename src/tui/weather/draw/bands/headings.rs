//! The two heading rows of a band: the date, the icon, the temperatures and the rain sum of
//! each day, then its wind and its snow, centred over the day.

use std::ops::Range;

use ratatui::style::{Modifier, Style};

use super::{
    Band, Cell, HEADING_MIDNIGHT,
    rows::{Kind, Row},
};
use crate::{
    meteo::codes::condition,
    model::Day,
    tui::weather::{format, frame::truncate_width},
};

impl Band<'_> {
    /// The first heading row: for each day the date, the icon with the maximum and the minimum,
    /// and the rain sum, centred over the day. `Thu 19 Nov  ⛅  ▲11° ▼8°  3.6 mm`. A narrow
    /// column drops the rain sum, then the icon, then the temperatures.
    pub(super) fn date_heading(&self) -> Row {
        self.heading(true, |day| {
            let date = format::date(day.date);
            let temperatures = format!(
                "▲{}° ▼{}°",
                format::degrees(day.temperature_max),
                format::degrees(day.temperature_min)
            );
            let icon = format::with_glyph(condition(day.weather_code).glyph(true), &temperatures);
            let sum = format!("{:.1} mm", day.precipitation_sum);
            vec![
                vec![date.clone(), icon.clone(), sum],
                vec![date.clone(), icon],
                vec![date.clone(), temperatures],
                vec![date],
            ]
        })
    }

    /// The second heading row: for each day the strongest wind with the gusts, and the snow sum
    /// on a day with snow: `↙ 23—45 km/h  2.6 cm snow`. The icon of the date heading shows the
    /// condition. A narrow column drops the last parts first.
    pub(super) fn weather_heading(&self) -> Row {
        self.heading(false, |day| {
            let mut parts = vec![format::day_wind(day)];
            parts.extend(
                day.snowfall_sum
                    .filter(|&snow| format::has_snow(snow))
                    .map(format::snowfall),
            );
            (1..=parts.len())
                .rev()
                .map(|count| parts[..count].to_vec())
                .collect()
        })
    }

    /// A heading row with the parts of each day centred over its column. `variants` gives the
    /// parts of a day from the widest to the narrowest. All days take the first variant that
    /// fits each day, so the headings line up. With `bold_first`, the first part is bold. A
    /// solid line runs through each midnight.
    fn heading(&self, bold_first: bool, variants: impl Fn(&Day) -> Vec<Vec<String>>) -> Row {
        let mut cells = self.crossed((' ', Style::new()), HEADING_MIDNIGHT);
        let variants: Vec<Vec<Vec<String>>> = self.days.iter().map(variants).collect();
        let text_columns: Vec<Range<usize>> = self.heading_columns().collect();
        let width = text_columns
            .iter()
            .map(ExactSizeIterator::len)
            .min()
            .unwrap_or(0);
        let last = variants
            .iter()
            .map(Vec::len)
            .min()
            .unwrap_or(0)
            .saturating_sub(1);
        let chosen = (0..last)
            .find(|&index| {
                variants
                    .iter()
                    .all(|day| joined(&day[index]).chars().count() <= width)
            })
            .unwrap_or(last);
        for (day, columns) in variants.iter().zip(text_columns) {
            let Some(parts) = day.get(chosen) else {
                continue;
            };
            let text = truncate_width(&joined(parts), columns.len());
            let bold = match parts.first() {
                Some(first) if bold_first => first.chars().count(),
                _ => 0,
            };
            place_centred(&mut cells, columns, &text, bold);
        }
        Row::text(Kind::Free, cells)
    }

    /// The columns of the heading text of each day. With midnight lines, each day keeps one blank
    /// cell on both sides, so no text touches a line.
    fn heading_columns(&self) -> impl Iterator<Item = Range<usize>> + '_ {
        let margin = usize::from(self.days.len() > 1);
        self.day_columns().map(move |columns| {
            let end = columns.end.saturating_sub(margin);
            (columns.start + margin).min(end)..end
        })
    }
}

/// The parts of a heading, apart by two spaces.
fn joined(parts: &[String]) -> String {
    parts.join("  ")
}

/// Writes `text` into `cells` in the middle of `columns`. The first `bold` characters are bold.
fn place_centred(cells: &mut [Cell], columns: Range<usize>, text: &str, bold: usize) {
    let offset = columns.len().saturating_sub(text.chars().count()) / 2;
    let start = columns.start + offset;
    let end = columns.end.min(cells.len());
    let cells = cells[start.min(end)..end].iter_mut();
    for (index, (cell, character)) in cells.zip(text.chars()).enumerate() {
        let style = if index < bold {
            Style::new().add_modifier(Modifier::BOLD)
        } else {
            Style::new()
        };
        *cell = (character, style);
    }
}
