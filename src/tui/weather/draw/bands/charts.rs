//! The curve rows and the bar rows of a band, with the labels of their scales, the ticks and
//! the line at 0 °C.

use ratatui::style::{Color, Style};

use super::{
    Band, Cell, MIDNIGHT, Scale,
    rows::{Axis, Kind, Row},
};
use crate::{
    chart::{
        braille::{self, curve},
        colors, half_steps,
        rain::{self, bars},
    },
    tui::weather::{format, frame},
};

/// The empty braille cell of the curve rows.
const BRAILLE_BLANK: char = '\u{2800}';

/// The tick of a labelled row and of a half step right of each vertical line. Both sit at the
/// top edge of the cell, where the scale puts the value of the row.
const LABEL_TICK: char = '▔';
const HALF_TICK: char = '⠉';

/// The cells of a tick right of the y-axis and of each midnight line.
const TICK_CELLS: usize = 1;

/// The line at 0 °C through the curve: the top dots of the cell, at the value of the row.
const FREEZING_LINE: char = '⠉';

/// The Nerd Font glyph `weather-snowflake_cold` before the label of 0 °C.
const FREEZING_GLYPH: char = '\u{e36f}';

impl Band<'_> {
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

/// The foreground of an xterm 256-color index.
const fn indexed(index: u8) -> Style {
    Style::new().fg(Color::Indexed(index))
}
