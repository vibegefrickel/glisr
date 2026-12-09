//! The numbers of the POI rows on the tile map (`facts::numbers`), as cells over the picture.
//! Each row gets one label right of its first POI. A label that would cover another label or
//! leave the box stays out, so a crowded map keeps its first labels in the order of the track.

use std::collections::HashSet;

use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Modifier, Style},
};

use tuilibr::cells::trunc_to_i64;

use super::Window;
use crate::{
    model::{Adventure, Poi},
    pois::facts,
    tui::routes::app::App,
};

/// The style of a label: black on white, so it reads on every map layer and covers the picture.
const LABEL: Style = Style::new()
    .fg(Color::Black)
    .bg(Color::White)
    .add_modifier(Modifier::BOLD);

/// Draws the labels into `area`, the buffer of the whole map, whose rows start `window.cut`
/// rows above the pane. Nothing without the tile map.
pub(super) fn draw_labels(
    frame: &mut Frame<'_>,
    app: &App,
    adventure: &Adventure,
    (area, window): (Rect, Window),
) {
    let Some(drawn) = app.map_view.drawn else {
        return;
    };
    let Some((_, pois)) = app.shown_pois(adventure) else {
        return;
    };
    let all: Vec<&Poi> = pois.iter().collect();
    let cell = (
        f64::from(drawn.frame.width) / f64::from(drawn.cells.0.max(1)),
        f64::from(drawn.frame.height) / f64::from(drawn.cells.1.max(1)),
    );
    // The top left cell of the box in the buffer of the whole map.
    let top = i32::from(window.area.y) - i32::from(window.cut);
    let origin = (drawn.origin.0, drawn.origin.1 - top);
    let (pan_x, pan_y) = app.map_view.pan;
    let box_area = Rect {
        x: u16::try_from(origin.0).unwrap_or_default(),
        y: u16::try_from(origin.1).unwrap_or_default(),
        width: drawn.cells.0,
        height: drawn.cells.1,
    }
    .intersection(area);
    let mut taken: HashSet<(u16, u16)> = HashSet::new();
    for (index, row) in facts::rows(&all, facts::row_m(adventure.activity))
        .iter()
        .enumerate()
    {
        let Some(first) = row.first() else {
            continue;
        };
        let (x, y) = drawn.frame.pixel(first.at);
        let column = i64::from(origin.0 + pan_x) + trunc_to_i64(x / cell.0) + 1;
        let line = i64::from(origin.1 + pan_y) + trunc_to_i64(y / cell.1);
        let text = (index + 1).to_string();
        let (Ok(column), Ok(line), Ok(width)) = (
            u16::try_from(column),
            u16::try_from(line),
            u16::try_from(text.len()),
        ) else {
            continue;
        };
        let cells: Vec<(u16, u16)> = (column..column + width).map(|x| (x, line)).collect();
        let inside = cells.iter().all(|&(x, y)| {
            x >= box_area.left()
                && x < box_area.right()
                && y >= box_area.top()
                && y < box_area.bottom()
        });
        if !inside || cells.iter().any(|cell| taken.contains(cell)) {
            continue;
        }
        frame.buffer_mut().set_string(column, line, &text, LABEL);
        // A free cell on each side keeps two labels apart.
        taken.extend((column.saturating_sub(1)..=column + width).map(|x| (x, line)));
    }
}
