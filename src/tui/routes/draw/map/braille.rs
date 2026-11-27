//! The tracks in braille dots, for a terminal without pictures and until the picture of the
//! tiles comes.

use ratatui::{
    Frame,
    layout::{Position, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
};

use crate::{
    areas::sections,
    chart::{braille::braille, track::Viewport},
    map::{Mark, Pin, Stroke},
    model::{Coordinate, TrackKind},
    tracks::shape::Shapes,
    tui::{
        frame,
        routes::draw::{
            map::{failure, mark_color},
            pois, track_color as color,
        },
    },
};

/// The tracks in braille dots: the map without pictures, and until the picture comes. The
/// sections of the areas cover the track of the view in their colours. A track that does not
/// load shows its error in the box.
pub(super) fn draw_braille(
    frame: &mut Frame<'_>,
    shapes: &Shapes,
    (strokes, marks): (&[Stroke], &[Mark]),
    viewport: Viewport,
    inner: Rect,
) {
    let errors: Vec<Line<'static>> = [TrackKind::Planned, TrackKind::Tracked]
        .into_iter()
        .filter_map(|kind| shapes.error(kind).map(|error| (kind, error)))
        .map(|(kind, error)| Line::from(Span::styled(failure(kind, error), frame::note())))
        .collect();
    let mut layers: Vec<(Vec<Vec<Coordinate>>, Style)> = Vec::new();
    for stroke in strokes {
        let Some(shape) = shapes.get(stroke.kind) else {
            continue;
        };
        let style = if stroke.bright {
            Style::new().fg(color(stroke.kind))
        } else {
            frame::dim()
        };
        layers.push((shape.lines.clone(), style));
    }
    for mark in marks {
        if let Some(shape) = shapes.get(mark.kind) {
            let pieces = sections::pieces(&shape.lines, &shape.metres, mark.from_m, mark.to_m);
            layers.push((pieces, Style::new().fg(mark_color(mark))));
        }
    }
    let buffer = frame.buffer_mut();
    for (lines, style) in layers {
        for (row, bits) in viewport.cells(&lines).iter().enumerate() {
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

/// The POIs on the braille map: a `•` in the cell of each POI, a `◆` for the POI in the
/// centre.
pub(super) fn draw_braille_pins(
    frame: &mut Frame<'_>,
    pins: &[Pin],
    viewport: Viewport,
    inner: Rect,
) {
    let buffer = frame.buffer_mut();
    for pin in pins {
        let (column, row) = viewport.cell(pin.at);
        let (Ok(column), Ok(row)) = (u16::try_from(column), u16::try_from(row)) else {
            continue;
        };
        if column >= inner.width || row >= inner.height {
            continue;
        }
        let position = Position::new(inner.x + column, inner.y + row);
        if let Some(cell) = buffer.cell_mut(position) {
            let symbol = if pin.focused { '◆' } else { '•' };
            cell.set_char(symbol).set_style(
                Style::new()
                    .fg(pois::POI_COLOR)
                    .add_modifier(Modifier::BOLD),
            );
        }
    }
}
