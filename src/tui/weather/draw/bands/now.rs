//! The line of the current time: its column in the band of today, the red line through the
//! charts and `NOW` in the hour axis.

use jiff::civil::DateTime;
use ratatui::style::{Color, Modifier, Style};
use tuilibr::cells;

use super::{
    Band, Cell, MIDNIGHT,
    rows::{Kind, Row},
};

/// The vertical line of the current time.
const NOW_LINE: char = '┃';

/// The text of the current time in the axis row.
const NOW_LABEL: &str = "NOW";

impl Band<'_> {
    /// The screen column of the current time, if the band holds today. The line moves through
    /// the hour with the minutes.
    pub(super) fn now_column(&self, now: DateTime) -> Option<usize> {
        if self.width == 0 || !self.days.iter().any(|day| day.date == now.date()) {
            return None;
        }
        // shortcut: the night of the autumn change has two hours labelled 02:00, and the line takes
        // the second one from 02:00 to 03:00 summer time, one hour late. Fix it with the offset of
        // each hour in `Hour` if that hour matters.
        let index = self.hours.iter().rposition(|hour| hour.time <= now)?;
        let into = now.duration_since(self.hours[index].time).as_secs_f64() / 3600.0;
        let time = index as f64 + into.clamp(0.0, 1.0);
        let column = cells::trunc_to_usize(time * self.width as f64 / self.hours.len() as f64);
        Some(self.shift(column.min(self.width - 1)))
    }
}

/// Draws the red line of the current time through the curve, the bars and the rule above the
/// hour axis. The cells before it keep their colors. The axis row shows `NOW` around it instead.
pub(super) fn mark_now(row: &mut Row, now: usize) {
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
pub(super) fn now_label(cells: &mut [Cell], now: usize) {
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
