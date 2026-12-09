//! The legend of the map colours: one row in the bottom border of the Map box, right aligned.
//! `zl` hides it and shows it again. It names the tracks, the POI groups and the overlays that the
//! map shows.

use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Style},
    text::{Line, Span},
    widgets::Paragraph,
};

use crate::{
    map::layer::Routes,
    model::{Adventure, PoiGroup, TrackKind},
    tui::{
        frame::display_width,
        routes::draw::{AREA_COLOR, poi_color, track_style},
    },
};

/// The cells between two entries.
const GAP: usize = 2;

/// The entries of the legend: the mark, its style and its name.
#[derive(Debug, Default)]
pub(in crate::tui::routes::draw) struct Legend(Vec<(&'static str, Style, &'static str)>);

impl Legend {
    /// The entries for what the map shows: the tracks of `adventure`, the four POI groups, the
    /// areas and the kinds of marked routes. `shown` is `false` while `zl` hides the legend.
    /// The routes keep the colours of Waymarked Trails, so their mark has no colour.
    pub(in crate::tui::routes::draw) fn new(
        shown: bool,
        adventure: &Adventure,
        pois: bool,
        (areas, routes): (bool, &[Routes]),
    ) -> Self {
        if !shown {
            return Self::default();
        }
        let mut entries: Vec<(&'static str, Style, &'static str)> =
            [TrackKind::Planned, TrackKind::Tracked]
                .into_iter()
                .filter(|&kind| adventure.track(kind).is_some())
                .map(|kind| ("━", track_style(kind), kind.key()))
                .collect();
        if pois {
            entries.extend(PoiGroup::ALL.map(|group| ("●", fg(poi_color(group)), group.name())));
        }
        if areas {
            entries.push(("■", fg(AREA_COLOR), "Protected area"));
        }
        entries.extend(
            routes
                .iter()
                .map(|routes| ("┅", Style::new(), routes.name())),
        );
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

    /// Draws the entries into the bottom border `row` of the Map box: right aligned, with a
    /// space on each side and two border cells to the corner. Without room, it draws nothing.
    pub(in crate::tui::routes::draw) fn draw(&self, frame: &mut Frame<'_>, row: Rect) {
        let width = self.width();
        if width == 0 || width + 4 > row.width {
            return;
        }
        let mut spans = vec![Span::raw(" ")];
        for (index, (mark, style, name)) in self.0.iter().enumerate() {
            if index > 0 {
                spans.push(Span::raw(" ".repeat(GAP)));
            }
            spans.push(Span::styled(*mark, *style));
            spans.push(Span::raw(format!(" {name}")));
        }
        spans.push(Span::raw(" "));
        let area = Rect {
            x: row.right() - width - 4,
            width: width + 2,
            height: 1,
            ..row
        };
        frame.render_widget(Paragraph::new(Line::from(spans)), area);
    }
}

/// The colour of a POI group or of the areas.
const fn fg(color: Color) -> Style {
    Style::new().fg(color)
}
