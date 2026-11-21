//! The header of the weather pane and the rule under it. With room, the header has 4 rows beside
//! the picture box: the place, the current weather, the values of today and the sun row. A small
//! pane gets a short header of 2 rows: the bold title and one row of weather.

mod rows;
mod sun;
#[cfg(test)]
mod tests;

use jiff::Timestamp;
use ratatui::{
    Frame,
    layout::Rect,
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
};
use rows::{full_rows, short_row};
use tuilibr::cells;

use crate::{
    meteo::codes::condition,
    model::Place,
    tui::pictures::PictureCache,
    tui::weather::{
        app::{App, Pane},
        draw::{bands::SMALLEST_ROWS, icon::weather_icon, weather::place_title},
        frame::{self, HEADER_ROWS, display_width, lines::rule, truncate_width},
    },
};

/// The lowest pane with the header of 4 rows: the header, its rule and the smallest band.
const FULL_MIN_HEIGHT: u16 = HEADER_ROWS + 1 + SMALLEST_ROWS;
/// The narrowest pane with the header of 4 rows. `frame::draw_header` needs 12 columns for the
/// picture, 2 columns around it and 10 columns for the text.
const FULL_MIN_WIDTH: u16 = 24;

/// Separates the parts of a header row.
const SEPARATOR: &str = " · ";

/// The parts of one header row. With `bold_first`, the first part is the bold title. A narrow
/// row first tries `short_last` in place of the last part.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Row {
    parts: Vec<String>,
    short_last: Option<String>,
    bold_first: bool,
}

impl Row {
    /// A row of plain parts, without a bold title and without a short last part.
    const fn plain(parts: Vec<String>) -> Self {
        Self {
            parts,
            short_last: None,
            bold_first: false,
        }
    }

    /// The row in `width` cells, with the title in bold.
    fn line(&self, width: usize) -> Line<'static> {
        let text = self.fitted(width);
        let bold = match self.parts.first() {
            Some(title) if self.bold_first => title.chars().count(),
            _ => 0,
        };
        let split = text
            .char_indices()
            .nth(bold)
            .map_or(text.len(), |(index, _)| index);
        let (title, rest) = text.split_at(split);
        Line::from(vec![
            Span::styled(title.to_owned(), Style::new().add_modifier(Modifier::BOLD)),
            Span::raw(rest.to_owned()),
        ])
    }

    /// The text in `width` cells. The row takes the short last part, then drops whole parts
    /// from the end. When the first part alone is too wide, it ends with `…`.
    fn fitted(&self, width: usize) -> String {
        let all = self.parts.join(SEPARATOR);
        if display_width(&all) <= width {
            return all;
        }
        if let (Some(short), Some((_, rest))) = (&self.short_last, self.parts.split_last()) {
            let shortened = [rest, std::slice::from_ref(short)].concat().join(SEPARATOR);
            if display_width(&shortened) <= width {
                return shortened;
            }
        }
        let count = (1..self.parts.len())
            .rev()
            .find(|&count| display_width(&self.parts[..count].join(SEPARATOR)) <= width)
            .unwrap_or(1)
            .min(self.parts.len());
        truncate_width(&self.parts[..count].join(SEPARATOR), width)
    }
}

/// Draws the header and its rule. Returns the area below the rule, or `None` when the pane has
/// no room for the rule.
pub(super) fn draw_header(
    frame: &mut Frame<'_>,
    app: &App,
    place: &Place,
    pictures: &mut PictureCache,
    area: Rect,
    now: Timestamp,
) -> Option<Rect> {
    if has_full_room(area)
        && let Some(below) = draw_full_header(frame, app, place, pictures, area, now)
    {
        return Some(below);
    }
    draw_short_header(frame, app, place, area, now)
}

/// The header of 4 rows needs a band below it and room for the text beside the picture box.
const fn has_full_room(area: Rect) -> bool {
    area.width >= FULL_MIN_WIDTH && area.height >= FULL_MIN_HEIGHT
}

/// The header of 4 rows with the picture of the current weather at the left, or its glyph
/// without pictures, and its rule. The picture dims with the pane. Returns the area below the
/// rule, or `None` before the first forecast.
fn draw_full_header(
    frame: &mut Frame<'_>,
    app: &App,
    place: &Place,
    pictures: &mut PictureCache,
    area: Rect,
    now: Timestamp,
) -> Option<Rect> {
    let forecast = app.forecast(place)?;
    let current = condition(forecast.current.weather_code);
    let mut icon = weather_icon(pictures, Some((current, forecast.current.is_day)));
    let draw = if app.pane == Pane::Places {
        frame::draw_dimmed_header
    } else {
        frame::draw_header
    };
    let areas = draw(frame, Some(&mut icon), area, FULL_MIN_HEIGHT)?;
    // The text keeps one column away from the right side, as in the short header.
    let width = usize::from(areas.text.width.saturating_sub(1));
    let lines: Vec<Line<'_>> = full_rows(place, forecast, now)
        .iter()
        .map(|row| row.line(width))
        .collect();
    frame.render_widget(Paragraph::new(lines), areas.text);
    Some(areas.below)
}

/// The header of 2 rows, the bold title and the weather, one column away from the sides, and
/// its rule across `area`. Returns the area below the rule, or `None` when the pane has no room
/// for the rule.
fn draw_short_header(
    frame: &mut Frame<'_>,
    app: &App,
    place: &Place,
    area: Rect,
    now: Timestamp,
) -> Option<Rect> {
    let text_area = Rect {
        x: area.x.saturating_add(1).min(area.right()),
        width: area.width.saturating_sub(2),
        ..area
    };
    let rows = [
        Row {
            bold_first: true,
            ..Row::plain(vec![place_title(place)])
        },
        short_row(place, app.forecast(place), now),
    ];
    let header_rows = cells::to_u16(rows.len());
    for (row, y) in rows.iter().zip(area.y..area.bottom()) {
        frame.render_widget(
            Paragraph::new(row.line(usize::from(text_area.width))),
            Rect {
                y,
                height: 1,
                ..text_area
            },
        );
    }
    if area.height <= header_rows {
        return None;
    }
    let rule_row = area.y + header_rows;
    rule(
        frame.buffer_mut(),
        Rect {
            y: rule_row,
            height: 1,
            ..area
        },
    );
    Some(Rect {
        y: rule_row + 1,
        height: area.height - header_rows - 1,
        ..area
    })
}
