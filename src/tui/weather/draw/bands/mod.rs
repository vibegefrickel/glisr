//! The band of the weather pane: 3 days side by side as in v2.wttr.in, fewer in a narrow pane
//! and up to 5 in a wide one. The band has the headings of the days with a rule under them, one
//! temperature curve over all its hours, the icons and the wind between two dividers, the rain
//! bars, a rule and the hour axis. A dim line marks each midnight, with short ticks at the rows
//! of the scale labels. In the band of today, a red line marks the current time. `weather.rs`
//! builds the `BandView`.

use std::ops::Range;

use jiff::civil::DateTime;
use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
};
use tuilibr::cells;

use crate::{
    chart::column_of,
    model::{Day, Forecast, Hour},
    tui::weather::{
        app::BAND_DAYS,
        format,
        frame::{self, display_width, truncate_width},
    },
};

mod rows;
#[cfg(test)]
mod tests;

/// The rows of the smallest band: one heading, 2 curve rows, one bar row, the icons and the axis.
pub(crate) const SMALLEST_ROWS: u16 = 6;

/// The chart rows of the smallest band: 2 curve rows and one bar row.
const SMALLEST_CHART_ROWS: usize = 3;

/// The chart rows from which a divider row sits above and under the icons and the wind, and a
/// rule above the hour axis.
const SPACER_FROM_ROWS: usize = 10;

/// The narrowest column of one day. A narrower pane shows fewer days in each band.
const DAY_COLUMNS: usize = 16;

/// The narrowest column of a day in a band of more than 3 days. A wide pane gets a 4th and a
/// 5th day only while every day keeps this width: from 179 terminal columns for 4 days and
/// from 221 for 5 days in the layout `maximal`.
const WIDE_DAY_COLUMNS: usize = 28;

/// The most days of one band.
const MOST_BAND_DAYS: usize = 5;

/// The columns of the labels in the gutter, right-aligned. The widest labels are `0.5 mm`,
/// `100 mm`, `-10°` and the frost glyph slot with `0°`.
const LABEL_COLUMNS: usize = 6;

/// The gutter left of the charts: the labels and the y-axis line right after them.
const GUTTER: usize = LABEL_COLUMNS + 1;

/// The space above the most hourly rain and around the temperatures of the forecast.
const PADDING: f64 = 1.0;

/// The line at each midnight.
const MIDNIGHT: char = '┊';

/// The midnight line in the heading rows.
const HEADING_MIDNIGHT: char = '│';

/// The rule under the headings and the divider between the curve and the bars, and where they
/// cross a midnight line.
const RULE: char = '─';
const CROSSING: char = '┼';

/// The vertical line of the current time.
const NOW_LINE: char = '┃';

/// The text of the current time in the axis row.
const NOW_LABEL: &str = "NOW";

/// One cell of a row: the character and its style.
type Cell = (char, Style);

/// The scales of a place: all bands of the place use them, so the heights of the curves and of
/// the bars compare from band to band. The band rounds the ends out to the steps of its labels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Scale {
    /// 1 °C below the lowest temperature of the whole forecast.
    pub(crate) lowest: f64,
    /// 1 °C above the highest temperature of the whole forecast.
    pub(crate) highest: f64,
    /// The hourly rain that fills the bars: 1 mm above the most of the forecast.
    pub(crate) rain: f64,
}

impl Scale {
    /// Spans every hourly temperature and every daily maximum and minimum, and the most hourly
    /// rain, with 1 °C and 1 mm of room, so the curve and the bars never touch the edge.
    pub(crate) fn of(forecast: &Forecast) -> Self {
        let values = forecast.days.iter().flat_map(|day| {
            day.hours
                .iter()
                .map(|hour| hour.temperature)
                .chain([day.temperature_max, day.temperature_min])
        });
        let (lowest, highest) = values.fold((f64::INFINITY, f64::NEG_INFINITY), |range, value| {
            (range.0.min(value), range.1.max(value))
        });
        let rain = forecast
            .days
            .iter()
            .flat_map(|day| &day.hours)
            .map(|hour| hour.precipitation)
            .fold(0.0, f64::max)
            + PADDING;
        if lowest > highest {
            return Self {
                lowest: 0.0,
                highest: 0.0,
                rain,
            };
        }
        Self {
            lowest: lowest - PADDING,
            highest: highest + PADDING,
            rain,
        }
    }
}

/// Everything that one band draws.
#[derive(Debug, Clone)]
pub(crate) struct BandView<'a> {
    pub(crate) forecast: &'a Forecast,
    /// The indexes into `forecast.days` of the days of the band.
    pub(crate) days: Range<usize>,
    /// The days of a full band in this width. A last band with fewer days keeps the width of
    /// each day.
    pub(crate) band_days: usize,
    pub(crate) scale: Scale,
    /// The current time of the place, for the line of the current time.
    pub(crate) now: DateTime,
}

/// The days of one band in a pane `width` columns wide: 3, or fewer when a day gets less than
/// 16 columns, or up to 5 while each day gets 28 columns. A forecast of fewer `days` takes the
/// whole width, because no other band needs the same width of a day. One day at least.
pub(crate) fn days_per_band(width: u16, days: usize) -> usize {
    let chart = usize::from(width).saturating_sub(GUTTER);
    let fitting = |columns: usize| (chart + 1) / (columns + 1);
    let wide = fitting(WIDE_DAY_COLUMNS).min(MOST_BAND_DAYS);
    let count = if wide > BAND_DAYS {
        wide
    } else {
        fitting(DAY_COLUMNS).clamp(1, BAND_DAYS)
    };
    count.min(days.max(1))
}

/// Draws the band of `view` into `area`. The band fills the whole height.
pub(crate) fn draw_band(frame: &mut Frame<'_>, view: &BandView<'_>, area: Rect) {
    let Some(days) = view
        .forecast
        .days
        .get(view.days.clone())
        .filter(|days| !days.is_empty())
    else {
        return;
    };
    if area.is_empty() {
        return;
    }
    let band = Band::new(days, view.band_days, usize::from(area.width));
    let lines = band.lines(view, Rows::fit(area.height));
    for (line, y) in lines.into_iter().zip(area.y..area.bottom()) {
        frame.render_widget(
            Paragraph::new(line),
            Rect {
                y,
                height: 1,
                ..area
            },
        );
    }
}

/// The rows of a band for the height of the pane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Rows {
    /// The second heading row: the wind and the snow of each day.
    second_heading: bool,
    /// The rule under the headings.
    rule: bool,
    /// The rows of the curve, the bars, the two dividers around the icons and the wind, and the
    /// rule above the hour axis.
    chart: usize,
    wind: bool,
}

impl Rows {
    /// The smallest band has 6 rows. The rows above it go, in turn, to 3 chart rows, the wind,
    /// the second heading and the rule. The chart takes all other rows, so the band fills the
    /// pane. The curve takes about 60 % of the chart rows and the bars the rest, the curve first.
    /// From 10 chart rows, a divider row sits above and under the icons and the wind, and a rule
    /// sits above the hour axis.
    fn fit(height: u16) -> Self {
        let mut extra = usize::from(height.saturating_sub(SMALLEST_ROWS));
        let mut take = |wanted: usize| {
            let taken = wanted.min(extra);
            extra -= taken;
            taken
        };
        let chart = SMALLEST_CHART_ROWS + take(3);
        let wind = take(1) == 1;
        let second_heading = take(1) == 1;
        let rule = take(1) == 1;
        Self {
            second_heading,
            rule,
            chart: chart + take(usize::MAX),
            wind,
        }
    }

    /// The divider rows above and under the icons and the wind, and the rule above the hour axis.
    const fn spacer(self) -> bool {
        self.chart >= SPACER_FROM_ROWS
    }

    /// The chart rows of the two dividers and the rule above the hour axis.
    fn dividers(self) -> usize {
        3 * usize::from(self.spacer())
    }

    /// The curve rows: the larger part of the golden ratio. A chart without dividers rounds up,
    /// so the curve keeps its rows first.
    fn curve(self) -> usize {
        let part = (self.chart - self.dividers()) as f64 / std::f64::consts::GOLDEN_RATIO;
        let rows = if self.spacer() {
            part.round()
        } else {
            part.ceil()
        };
        cells::trunc_to_usize(rows)
    }

    /// The bar rows: the chart rows that the curve and the dividers leave.
    fn bars(self) -> usize {
        self.chart - self.dividers() - self.curve()
    }
}

/// What a row is, for the line of the current time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// A curve or a bar row, or the rule above the hour axis. The line of the current time
    /// covers it.
    Chart,
    /// The headings and the rule under them, the icons, the wind and the dividers around them.
    /// The line of the current time leaves them free.
    Free,
    /// The hour axis. It shows `NOW` at the current time.
    Axis,
}

/// What the gutter of a row shows at the y-axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Axis {
    /// No y-axis: the headings and the hour axis.
    None,
    /// The y-axis line next to the label: the curve, the icons, the wind and the bars.
    Line,
    /// A rule across the whole gutter that meets the y-axis with this character.
    Rule(char),
}

/// One row of a band: the label in the gutter and the cells right of it.
#[derive(Debug, Clone)]
struct Row {
    label: String,
    label_style: Style,
    /// A glyph in its own style before the label.
    mark: Option<Cell>,
    axis: Axis,
    kind: Kind,
    cells: Vec<Cell>,
}

/// The days of one band and the columns of their hours.
struct Band<'a> {
    days: &'a [Day],
    hours: Vec<&'a Hour>,
    /// The chart columns of all hours, without the midnight lines.
    width: usize,
    /// The chart column of the first hour of each day.
    starts: Vec<usize>,
}

impl<'a> Band<'a> {
    /// Every day gets the same width: the width of a full band of `band_days` days, less the
    /// midnight lines, split evenly.
    fn new(days: &'a [Day], band_days: usize, pane_width: usize) -> Self {
        let band_days = band_days.max(days.len()).max(1);
        let chart = pane_width.saturating_sub(GUTTER);
        let day_width = chart.saturating_sub(band_days - 1) / band_days;
        let hours: Vec<&Hour> = days.iter().flat_map(|day| &day.hours).collect();
        let width = day_width * days.len();
        let mut first = 0;
        let starts = days
            .iter()
            .map(|day| {
                let column = column_of(first, hours.len(), width);
                first += day.hours.len();
                column
            })
            .collect();
        Self {
            days,
            hours,
            width,
            starts,
        }
    }

    /// The rows of the band from the top, with the midnight lines and the line of the current
    /// time.
    fn lines(&self, view: &BandView<'_>, rows: Rows) -> Vec<Line<'static>> {
        let mut all = vec![self.date_heading()];
        if rows.second_heading {
            all.push(self.weather_heading());
        }
        if rows.rule {
            all.push(self.rule_row());
        }
        all.extend(self.curve_rows(view.scale, rows.curve()));
        if rows.spacer() {
            all.push(self.divider_row());
        }
        all.push(self.icon_row());
        if rows.wind {
            all.push(self.wind_row());
        }
        if rows.spacer() {
            all.push(self.divider_row());
        }
        all.extend(self.bar_rows(view.scale, rows.bars()));
        if rows.spacer() {
            all.push(self.bottom_row());
        }
        all.push(self.axis_row());
        if let Some(now) = self.now_column(view.now) {
            for row in &mut all {
                mark_now(row, now);
            }
        }
        all.into_iter().map(line).collect()
    }

    /// The screen column of the chart column `column`: the midnight lines before it push it
    /// right.
    fn shift(&self, column: usize) -> usize {
        let lines = self
            .starts
            .iter()
            .skip(1)
            .filter(|&&start| start > 0 && start <= column)
            .count();
        column + lines
    }

    /// The cells of a chart row with a dim midnight line before the first column of each day
    /// after the first.
    fn separate(&self, cells: impl IntoIterator<Item = Cell>) -> Vec<Cell> {
        let mut separated = Vec::with_capacity(self.width + self.starts.len());
        for (column, cell) in cells.into_iter().enumerate() {
            if column > 0 && self.starts[1..].contains(&column) {
                separated.push((MIDNIGHT, frame::dim()));
            }
            separated.push(cell);
        }
        separated
    }

    /// A row of `fill` across the chart columns. Each midnight line shows `crossing` in `DarkGray`.
    fn crossed(&self, fill: Cell, crossing: char) -> Vec<Cell> {
        self.separate(std::iter::repeat_n(fill, self.width))
            .into_iter()
            .map(|cell| match cell.0 {
                MIDNIGHT => (crossing, frame::dim()),
                _ => cell,
            })
            .collect()
    }

    /// The screen columns of each day, without the midnight lines.
    fn day_columns(&self) -> impl Iterator<Item = Range<usize>> + '_ {
        let ends = self.starts.iter().skip(1).copied().chain([self.width]);
        self.starts
            .iter()
            .zip(ends)
            .enumerate()
            .map(|(index, (&start, end))| start + index..end + index)
    }

    /// The screen column of the current time, if the band holds today. The line moves through
    /// the hour with the minutes.
    fn now_column(&self, now: DateTime) -> Option<usize> {
        if self.width == 0 || !self.days.iter().any(|day| day.date == now.date()) {
            return None;
        }
        let index = self.hours.iter().rposition(|hour| hour.time <= now)?;
        let into = now.duration_since(self.hours[index].time).as_secs_f64() / 3600.0;
        let time = index as f64 + into.clamp(0.0, 1.0);
        let column = cells::trunc_to_usize(time * self.width as f64 / self.hours.len() as f64);
        Some(self.shift(column.min(self.width - 1)))
    }
}

/// Draws the red line of the current time through the curve, the bars and the rule above the
/// hour axis. The cells before it keep their colors. The axis row shows `NOW` around it instead.
fn mark_now(row: &mut Row, now: usize) {
    match row.kind {
        Kind::Chart => {
            if let Some(cell) = row.cells.get_mut(now) {
                *cell = (NOW_LINE, now_style());
            }
        }
        Kind::Axis => now_label(&mut row.cells, now),
        Kind::Free => {}
    }
}

/// Writes `NOW` into the axis row with its middle letter at the current time. The hour labels
/// that touch it give way.
fn now_label(cells: &mut [Cell], now: usize) {
    let length = NOW_LABEL.len();
    let Some(last) = cells.len().checked_sub(length) else {
        return;
    };
    let start = now.saturating_sub(length / 2).min(last);
    let touched = start.saturating_sub(1)..start + length + 1;
    let mut column = 0;
    while column < cells.len() {
        let is_text = |cell: &Cell| cell.0 != ' ' && cell.0 != MIDNIGHT;
        if !is_text(&cells[column]) {
            column += 1;
            continue;
        }
        let end = cells[column..]
            .iter()
            .position(|cell| !is_text(cell))
            .map_or(cells.len(), |offset| column + offset);
        if column < touched.end && touched.start < end {
            for cell in &mut cells[column..end] {
                cell.0 = ' ';
            }
        }
        column = end;
    }
    for (cell, letter) in cells[start..].iter_mut().zip(NOW_LABEL.chars()) {
        *cell = (letter, now_style());
    }
}

/// The style of the line and the label of the current time: red and bold, as the now line of
/// agendr. The maintainer chose this exception to the rule that every highlight goes through
/// `frame::accent()`. `src/chart/colors.rs` names it next to the gradient exception.
const fn now_style() -> Style {
    Style::new().fg(Color::Red).add_modifier(Modifier::BOLD)
}

/// The line of a row: the gutter, then the cells with their styles.
fn line(row: Row) -> Line<'static> {
    let mut spans = gutter(&row);
    let mut text = String::new();
    let mut style = None;
    for (character, cell_style) in row.cells {
        if let Some(previous) = style
            && previous != cell_style
        {
            spans.push(Span::styled(std::mem::take(&mut text), previous));
        }
        style = Some(cell_style);
        text.push(character);
    }
    if let Some(style) = style {
        spans.push(Span::styled(text, style));
    }
    Line::from(spans)
}

/// The gutter of a row: the label right-aligned with its glyph slot before it, then the
/// y-axis. A rule row draws its rule across the whole gutter instead.
fn gutter(row: &Row) -> Vec<Span<'static>> {
    let axis = match row.axis {
        Axis::None => ' ',
        Axis::Line => HEADING_MIDNIGHT,
        Axis::Rule(crossing) => {
            let rule = RULE.to_string().repeat(GUTTER - 1);
            return vec![Span::styled(format!("{rule}{crossing}"), frame::dim())];
        }
    };
    let mark = row
        .mark
        .map(|(glyph, style)| Span::styled(format::slot(glyph), style));
    let columns = LABEL_COLUMNS - mark.as_ref().map_or(0, Span::width);
    let label = truncate_width(&row.label, columns);
    let padding = " ".repeat(columns - display_width(&label));
    std::iter::once(Span::raw(padding))
        .chain(mark)
        .chain([
            Span::styled(label, row.label_style),
            Span::styled(axis.to_string(), frame::dim()),
        ])
        .collect()
}
