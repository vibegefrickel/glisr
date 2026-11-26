//! The map box with the tracks in braille dots, and the lines below the map: the elevation
//! profile of the track of the view, the notes, the post-trip notes and the links.
//!
//! The map draws the track of the view on top. In the views "planned" and "tracked", the other
//! track is dim. The view "both" draws both tracks in their colours.

use ratatui::{
    Frame,
    layout::{Position, Rect},
    style::Style,
    text::{Line, Span},
    widgets::{Block, Paragraph},
};

use crate::{
    chart::{
        braille::{self, braille},
        profile,
        track::Viewport,
    },
    model::{Adventure, Coordinate, TrackKind},
    tui::{
        frame::{self, display_width},
        routes::{
            app::{App, View},
            draw::{PLANNED_COLOR, TRACKED_COLOR},
        },
    },
};

/// The rows of the elevation profile.
const PROFILE_ROWS: usize = 4;

/// The colour of a track.
const fn color(kind: TrackKind) -> ratatui::style::Color {
    match kind {
        TrackKind::Planned => PLANNED_COLOR,
        TrackKind::Tracked => TRACKED_COLOR,
    }
}

/// Draws the box and the tracks in it. An area of fewer than 3 rows draws nothing.
pub(super) fn draw_map(frame: &mut Frame<'_>, app: &App, adventure: &Adventure, area: Rect) {
    if area.height < 3 || area.width < 3 {
        return;
    }
    let block = Block::bordered().border_style(frame::dim());
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let Some(shapes) = app.shapes.get(&adventure.id) else {
        frame.render_widget(Paragraph::new(LOADING).style(frame::note()), inner);
        return;
    };
    let Some((south_west, north_east)) = bounds(adventure) else {
        let note = "No track yet. `glisr route import <file.gpx>` adds one.";
        frame.render_widget(Paragraph::new(note).style(frame::note()), inner);
        return;
    };
    let Some(viewport) = Viewport::fit(
        south_west,
        north_east,
        usize::from(inner.width),
        usize::from(inner.height),
    ) else {
        return;
    };
    let errors: Vec<Line<'static>> = [TrackKind::Planned, TrackKind::Tracked]
        .into_iter()
        .filter_map(|kind| shapes.error(kind).map(|error| (kind, error)))
        .map(|(kind, error)| Line::from(Span::styled(failure(kind, error), frame::note())))
        .collect();
    let top = app.top_track(adventure);
    // The other track first, so the track of the view covers it.
    let mut kinds = [TrackKind::Planned, TrackKind::Tracked];
    if top == Some(TrackKind::Planned) {
        kinds.reverse();
    }
    let buffer = frame.buffer_mut();
    for kind in kinds {
        let Some(shape) = shapes.get(kind) else {
            continue;
        };
        let style = if app.view == View::Both || top == Some(kind) {
            Style::new().fg(color(kind))
        } else {
            frame::dim()
        };
        for (row, bits) in viewport.cells(&shape.lines).iter().enumerate() {
            for (column, &dots) in bits.iter().enumerate() {
                if dots == 0 {
                    continue;
                }
                let position = Position::new(
                    inner.x + tuilibr::cells::to_u16(column),
                    inner.y + tuilibr::cells::to_u16(row),
                );
                if let Some(cell) = buffer.cell_mut(position) {
                    cell.set_char(braille(dots)).set_style(style);
                }
            }
        }
    }
    frame.render_widget(Paragraph::new(errors), inner);
}

/// The text of the map box and the profile while a background task loads the shapes.
const LOADING: &str = "Loading the tracks…";

/// The text for a track whose file does not load.
fn failure(kind: TrackKind, error: &str) -> String {
    format!("The {} track does not load: {error}", kind.key())
}

/// The box around both tracks, so the two tracks share one scale.
fn bounds(adventure: &Adventure) -> Option<(Coordinate, Coordinate)> {
    adventure
        .tracks
        .iter()
        .map(|track| (track.stats.south_west, track.stats.north_east))
        .reduce(
            |(south_west, north_east), (other_south_west, other_north_east)| {
                (
                    Coordinate {
                        latitude: south_west.latitude.min(other_south_west.latitude),
                        longitude: south_west.longitude.min(other_south_west.longitude),
                    },
                    Coordinate {
                        latitude: north_east.latitude.max(other_north_east.latitude),
                        longitude: north_east.longitude.max(other_north_east.longitude),
                    },
                )
            },
        )
}

/// The lines below the map in `width` columns.
pub(super) fn below_lines(app: &App, adventure: &Adventure, width: usize) -> Vec<Line<'static>> {
    let mut lines = profile_lines(app, adventure, width);
    let sections = [
        ("Notes", text_lines(&adventure.notes, width)),
        ("Post-trip notes", text_lines(&adventure.post_notes, width)),
        (
            "Links",
            adventure
                .links
                .iter()
                .map(|link| {
                    Line::from(vec![
                        Span::raw(format!("{}  ", link.shown_label())),
                        Span::styled(link.url.clone(), frame::note()),
                    ])
                })
                .collect(),
        ),
    ];
    for (title, body) in sections {
        if !lines.is_empty() {
            lines.push(Line::default());
        }
        lines.push(Line::from(Span::styled(title, frame::heading())));
        if body.is_empty() {
            lines.push(Line::from(Span::styled("none", frame::note())));
        } else {
            lines.extend(body);
        }
    }
    lines
}

/// The heading of the profile with the heights, and the braille curve of the track of the view.
fn profile_lines(app: &App, adventure: &Adventure, width: usize) -> Vec<Line<'static>> {
    let Some(kind) = app.top_track(adventure) else {
        let text = if adventure.tracks.is_empty() {
            "No track yet.".to_owned()
        } else {
            format!("No {} track. Tab shows the other track.", app.view.name())
        };
        return vec![Line::from(Span::styled(text, frame::note()))];
    };
    let Some(shapes) = app.shapes.get(&adventure.id) else {
        return vec![Line::from(Span::styled(LOADING, frame::note()))];
    };
    if let Some(error) = shapes.error(kind) {
        let text = failure(kind, error);
        return vec![Line::from(Span::styled(text, frame::note()))];
    }
    let series = shapes
        .get(kind)
        .map_or(&[][..], |shape| shape.series.as_slice());
    let curve = profile::sample(series, width * 2).and_then(|values| {
        let range = profile::range(&values)?;
        Some(braille::curve(&values, range, width, PROFILE_ROWS))
    });
    let Some(rows) = curve else {
        let text = format!("The {} track has no elevations.", kind.key());
        return vec![Line::from(Span::styled(text, frame::note()))];
    };
    // The samples of the curve can miss a peak, so the heights come from the stats.
    let stats = adventure.track(kind).map(|track| track.stats);
    let heights = stats
        .and_then(|stats| Some((stats.lowest_m?, stats.highest_m?)))
        .map_or_else(String::new, |(lowest, highest)| {
            format!(" · {lowest}–{highest} m")
        });
    let heading = format!("Elevation of the {} track{heights}", kind.key());
    let style = Style::new().fg(color(kind));
    std::iter::once(Line::from(Span::styled(heading, frame::heading())))
        .chain(
            rows.into_iter()
                .map(|row| Line::from(Span::styled(row, style))),
        )
        .collect()
}

/// A text of the user, wrapped at the spaces to `width` columns. A word longer than the width
/// keeps its own line. An empty text has no lines.
fn text_lines(text: &str, width: usize) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    for paragraph in text.lines() {
        let mut line = String::new();
        for word in paragraph.split_whitespace() {
            if !line.is_empty() && display_width(&line) + 1 + display_width(word) > width {
                lines.push(Line::from(std::mem::take(&mut line)));
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
        lines.push(Line::from(line));
    }
    while lines.last().is_some_and(|line| line.width() == 0) {
        lines.pop();
    }
    lines
}
