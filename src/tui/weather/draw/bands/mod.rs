//! The band of the weather pane: 3 days side by side as in v2.wttr.in, fewer in a narrow pane
//! and up to 5 in a wide one. The band has the headings of the days with a rule under them, one
//! temperature curve over all its hours, the icons and the wind between two dividers, the rain
//! bars, a rule and the hour axis. A dim line marks each midnight, with short ticks at the rows
//! of the scale labels. In the band of today, a red line marks the current time. `weather.rs`
//! builds the `BandView`.

use std::ops::Range;

use jiff::civil::DateTime;
use ratatui::{Frame, layout::Rect, style::Style, text::Line, widgets::Paragraph};

use crate::{
    chart::column_of,
    model::{Day, Forecast, Hour},
    tui::weather::{app::BAND_DAYS, frame},
};

mod charts;
mod headings;
mod layout;
mod now;
mod rows;
mod slots;
#[cfg(test)]
mod tests;

use layout::Rows;
use now::mark_now;
use rows::line;

/// The rows of the smallest band: one heading, 2 curve rows, one bar row, the icons and the axis.
pub(crate) const SMALLEST_ROWS: u16 = 6;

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
}
