//! The legend of the map colours: `zl` shows it in one row at the right end of a row of the map.
//!
//! The row is the attribution row at the bottom of the details pane, or the last row of the
//! braille map. The
//! picture store places whole pictures, so the legend never sits over the picture itself.

use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Style},
    text::{Line, Span},
    widgets::{Clear, Paragraph},
};

use crate::{
    map::render::{NATIONAL_PARK_COLOR, NO_NIGHT_COLOR, poi_color},
    model::PoiGroup,
    tui::frame::display_width,
};

/// The cells between two entries.
const GAP: usize = 2;

/// The entries of the legend: the mark, its colour and its name.
#[derive(Debug, Default)]
pub(super) struct Legend(Vec<(&'static str, [u8; 3], &'static str)>);

impl Legend {
    /// The entries for what the map shows: the four POI groups and the areas. `shown` is `false`
    /// while `zl` hides the legend.
    pub(super) fn new(shown: bool, pois: bool, areas: bool) -> Self {
        let mut entries = Vec::new();
        if shown && pois {
            entries.extend(PoiGroup::ALL.map(|group| ("●", poi_color(group), group.name())));
        }
        if shown && areas {
            entries.push(("■", NO_NIGHT_COLOR, "Nature reserve"));
            entries.push(("■", NATIONAL_PARK_COLOR, "National park"));
        }
        Self(entries)
    }

    /// The cells that the row needs, `0` without entries.
    pub(super) fn width(&self) -> u16 {
        let cells = self
            .0
            .iter()
            .map(|(mark, _, name)| display_width(mark) + 1 + display_width(name))
            .sum::<usize>()
            + GAP * self.0.len().saturating_sub(1);
        u16::try_from(cells).unwrap_or(u16::MAX)
    }

    /// Draws the entries at the right end of `row`, with one cell of margin. Without room, it
    /// draws nothing.
    pub(super) fn draw(&self, frame: &mut Frame<'_>, row: Rect) {
        let width = self.width();
        if width == 0 || width + 1 > row.width {
            return;
        }
        let mut spans = Vec::new();
        for (index, (mark, [red, green, blue], name)) in self.0.iter().enumerate() {
            if index > 0 {
                spans.push(Span::raw(" ".repeat(GAP)));
            }
            spans.push(Span::styled(
                *mark,
                Style::new().fg(Color::Rgb(*red, *green, *blue)),
            ));
            spans.push(Span::raw(format!(" {name}")));
        }
        let area = Rect {
            x: row.right() - width - 1,
            width,
            height: 1,
            ..row
        };
        frame.render_widget(Clear, area);
        frame.render_widget(Paragraph::new(Line::from(spans)), area);
    }
}
