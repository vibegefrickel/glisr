//! The rows of a band: the two heading rows and the rule under them, the curve, the icons and
//! the wind between two dividers, the rain bars, the rule above the hour axis and the hour axis.

use std::ops::Range;

use ratatui::style::{Color, Modifier, Style};

use super::{Axis, Band, CROSSING, Cell, HEADING_MIDNIGHT, Kind, MIDNIGHT, RULE, Row, Scale};
use crate::{
    chart::{
        axis::Slots,
        braille::{self, curve},
        colors, half_steps,
        rain::{self, bars},
    },
    meteo::codes::condition,
    model::{Day, Hour},
    tui::weather::{
        format,
        frame::{self, truncate_width},
    },
};

/// The empty braille cell of the curve rows.
const BRAILLE_BLANK: char = '\u{2800}';

/// The tick of a labelled row and of a half step right of each vertical line. Both sit at the
/// top edge of the cell, where the scale puts the value of the row.
const LABEL_TICK: char = '▔';
const HALF_TICK: char = '⠉';

/// The cells of a tick right of the y-axis and of each midnight line.
const TICK_CELLS: usize = 1;

/// Where the rule under the headings meets the y-axis, which starts below it.
const AXIS_START: char = '┬';

/// Where the rule above the hour axis meets the y-axis, which ends above it.
const AXIS_END: char = '┴';

/// The line at 0 °C through the curve: the top dots of the cell, at the value of the row.
const FREEZING_LINE: char = '⠉';

/// The Nerd Font glyph `weather-snowflake_cold` before the label of 0 °C.
const FREEZING_GLYPH: char = '\u{e36f}';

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

    /// The thin rule under the headings, across the gutter and each day column. It meets the
    /// y-axis with `┬`, where the axis starts, and crosses each midnight line with `┼`.
    pub(super) fn rule_row(&self) -> Row {
        Row {
            kind: Kind::Free,
            ..self.ruled(AXIS_START)
        }
    }

    /// The divider above and under the icons and the wind: the same line as the rule, but it
    /// crosses the y-axis with `┼`. The line of the current time does not cross it.
    pub(super) fn divider_row(&self) -> Row {
        Row {
            kind: Kind::Free,
            ..self.ruled(CROSSING)
        }
    }

    /// The rule under the bars and above the hour axis. It ends the y-axis with `┴`.
    pub(super) fn bottom_row(&self) -> Row {
        self.ruled(AXIS_END)
    }

    /// A rule across the gutter and the chart that meets the y-axis with `axis`.
    fn ruled(&self, axis: char) -> Row {
        Row {
            axis: Axis::Rule(axis),
            ..Row::text(Kind::Chart, self.crossed((RULE, frame::dim()), CROSSING))
        }
    }

    /// The curve rows. Each cell takes the gradient color of the temperature at its column. The
    /// gutter shows the scale, rounded out to its steps: its ends and even steps between them.
    /// A dark blue line marks 0 °C, with the frost glyph before its label. The scale always
    /// labels 0 °C when it holds it.
    pub(super) fn curve_rows(&self, scale: Scale, rows: usize) -> Vec<Row> {
        let temperatures: Vec<f64> = self.hours.iter().map(|hour| hour.temperature).collect();
        let range = braille::Range {
            lowest: scale.lowest,
            highest: scale.highest,
        }
        .rounded(rows);
        let styles: Vec<Style> = braille::column_values(&temperatures, self.width)
            .into_iter()
            .map(|value| indexed(colors::temperature(value)))
            .collect();
        let labels = braille::scale_labels(range, rows);
        let freezing = (range.lowest <= 0.0 && 0.0 <= range.highest)
            .then(|| braille::row_of(0.0, range, rows));
        let mut chart: Vec<Row> = curve(&temperatures, range, self.width, rows)
            .into_iter()
            .enumerate()
            .map(|(row, text)| {
                let label = labels.iter().find(|&&(label_row, _)| label_row == row);
                let mut chart = self.chart_row(
                    label.map_or_else(String::new, |&(_, value)| format::temperature(value)),
                    Style::new(),
                    &text,
                    &styles,
                );
                if freezing == Some(row) {
                    let line = (FREEZING_LINE, indexed(colors::FREEZING));
                    fill_blank(&mut chart.cells, BRAILLE_BLANK, line);
                    if label.is_some() {
                        chart.mark = Some((FREEZING_GLYPH, indexed(colors::FREEZING)));
                    }
                }
                chart
            })
            .collect();
        let halves = half_steps(&labels, |value| braille::row_of(value, range, rows));
        add_ticks(&mut chart, &labels, &halves, BRAILLE_BLANK);
        chart
    }

    /// The bar rows. Each bar takes the blue of the rain probability of its hours, or the white
    /// of snow when its hours have snowfall. The gutter shows the scale of the bars in light
    /// blue, rounded up to its steps.
    pub(super) fn bar_rows(&self, scale: Scale, rows: usize) -> Vec<Row> {
        let rain: Vec<f64> = self.hours.iter().map(|hour| hour.precipitation).collect();
        let probabilities: Vec<f64> = self
            .hours
            .iter()
            .map(|hour| f64::from(hour.precipitation_probability.unwrap_or(0)))
            .collect();
        let snowfall: Vec<f64> = self
            .hours
            .iter()
            .map(|hour| hour.snowfall.unwrap_or(0.0))
            .collect();
        let styles: Vec<Style> = rain::column_values(&probabilities, self.width)
            .into_iter()
            .zip(rain::column_values(&snowfall, self.width))
            .map(|(probability, snow)| indexed(colors::bar(probability, snow)))
            .collect();
        let top = rain::rounded_top(scale.rain, rows);
        let scale = rain::scale_labels(top, rows);
        let labels: Vec<(usize, String)> = scale
            .iter()
            .map(|&(row, value)| (row, format::millimetres(value)))
            .collect();
        let texts = bars(&rain, top, self.width, rows);
        let mut chart = self.labelled_rows(texts, &labels, indexed(colors::RAIN_LABEL), &styles);
        let halves = half_steps(&scale, |value| rain::row_of(value, top, rows));
        add_ticks(&mut chart, &scale, &halves, ' ');
        chart
    }

    /// The chart rows of `texts`, with the label of each labelled row in the gutter.
    fn labelled_rows(
        &self,
        texts: Vec<String>,
        labels: &[(usize, String)],
        label_style: Style,
        styles: &[Style],
    ) -> Vec<Row> {
        texts
            .into_iter()
            .enumerate()
            .map(|(row, text)| {
                let label = labels
                    .iter()
                    .find(|(label_row, _)| *label_row == row)
                    .map_or_else(String::new, |(_, label)| label.clone());
                self.chart_row(label, label_style, &text, styles)
            })
            .collect()
    }

    /// A curve or a bar row with the style of each column and the midnight lines.
    fn chart_row(&self, label: String, label_style: Style, text: &str, styles: &[Style]) -> Row {
        let cells = text.chars().enumerate().map(|(column, character)| {
            (character, styles.get(column).copied().unwrap_or_default())
        });
        Row {
            label,
            label_style,
            axis: Axis::Line,
            ..Row::text(Kind::Chart, self.separate(cells))
        }
    }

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

impl Row {
    /// A row without a label in the gutter.
    const fn text(kind: Kind, cells: Vec<Cell>) -> Self {
        Self {
            label: String::new(),
            label_style: Style::new(),
            mark: None,
            axis: Axis::None,
            kind,
            cells,
        }
    }
}

/// Short ticks right of the y-axis and right of each midnight line, in the blank cells only, so
/// the curve and the bars cover them: `▔` on the rows of the labels, `⠉` on the rows of the half
/// steps. Both sit at the top edge of the cell, on the value of the row.
fn add_ticks(rows: &mut [Row], labels: &[(usize, f64)], halves: &[usize], blank: char) {
    let ticks = labels
        .iter()
        .map(|&(row, _)| (row, LABEL_TICK))
        .chain(halves.iter().map(|&row| (row, HALF_TICK)));
    for (row, tick) in ticks {
        let Some(row) = rows.get_mut(row) else {
            continue;
        };
        // The y-axis sits just left of the first cell.
        let starts: Vec<usize> = std::iter::once(0)
            .chain(
                (0..row.cells.len())
                    .filter(|&column| row.cells[column].0 == MIDNIGHT)
                    .map(|line| line + 1),
            )
            .collect();
        for start in starts {
            for column in start..(start + TICK_CELLS).min(row.cells.len()) {
                if row.cells[column].0 == blank {
                    row.cells[column] = (tick, frame::dim());
                }
            }
        }
    }
}

/// Replaces every `blank` cell of a row with `line`.
fn fill_blank(cells: &mut [Cell], blank: char, line: Cell) {
    for cell in cells.iter_mut().filter(|cell| cell.0 == blank) {
        *cell = line;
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

/// The foreground of an xterm 256-color index.
const fn indexed(index: u8) -> Style {
    Style::new().fg(Color::Indexed(index))
}
