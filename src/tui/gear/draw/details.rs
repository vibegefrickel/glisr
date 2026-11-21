//! The details of one list below its header: the bar chart of the categories, then the full
//! note and the links. The chart stays. The note and the links scroll together.

use ratatui::{
    Frame,
    layout::Rect,
    text::{Line, Span},
};

use crate::{
    model::{Link, List},
    tui::gear::{
        app::{App, ContentLine},
        colors,
        draw::{
            body::{draw_body, fit, heading_block, widest},
            chart,
        },
        format, frame,
    },
};

/// Draws the details into `area`, the room below the header. Returns the row of the rule under
/// the chart.
pub(super) fn draw_details(frame: &mut Frame<'_>, app: &mut App, area: Rect) -> Vec<u16> {
    app.content_width = usize::from(area.width);
    let (lines, body, rules) = {
        let Some(list) = app.selected_list() else {
            draw_body(frame, app, area, Vec::new());
            return Vec::new();
        };
        let mut rules = Vec::new();
        let mut top = area.y;
        let chart_rows = chart::chart_rows(list.categories.len(), area.height);
        if chart_rows > 0 {
            let chart_area = Rect {
                y: top,
                height: chart_rows,
                ..area
            };
            chart::draw_chart(frame, app, &list.categories, chart_area);
            rules.push(chart_area.bottom());
            top = chart_area.bottom() + 1;
        }
        let body = Rect {
            y: top.min(area.bottom()),
            height: area.bottom().saturating_sub(top),
            ..area
        };
        (body_lines(app, list, usize::from(area.width)), body, rules)
    };
    draw_body(frame, app, body, lines);
    rules
}

/// One line per note line, the heading of the links and one line per link.
fn body_lines(app: &App, list: &List, width: usize) -> Vec<Line<'static>> {
    let note = format::wrap(&list.description, width);
    let label = widest(list.links.iter().map(Link::shown_label), 0).min(width / 3);
    app.content_lines()
        .iter()
        .filter_map(|line| match line {
            ContentLine::Note(index) => Some(Line::from(Span::styled(
                note.get(*index).cloned().unwrap_or_default(),
                frame::note(),
            ))),
            ContentLine::Blank => Some(Line::default()),
            ContentLine::Links => Some(links_heading(list, width)),
            ContentLine::Link(id) => list.links.iter().find(|link| link.id == *id).map(|link| {
                let url = width.saturating_sub(label + 2);
                Line::from(vec![
                    Span::raw(fit(link.shown_label(), label)),
                    Span::raw("  "),
                    Span::styled(fit(&link.url, url), frame::dim()),
                ])
            }),
            _ => None,
        })
        .collect()
}

/// The heading of the links as a block in the neutral colour, with the link count or the hint
/// of `a`.
fn links_heading(list: &List, width: usize) -> Line<'static> {
    let summary = if list.links.is_empty() {
        "a adds a link".to_owned()
    } else {
        format::count(list.links.len(), "link", "links")
    };
    heading_block(
        "Links".to_owned(),
        summary,
        colors::neutral_heading(),
        width,
    )
}
