//! The layout of the boxes below the header: the map, the elevation, then a grid of two columns
//! with the POIs, the transport, the areas, the forecast, the links, the packing list, the notes
//! and the post-trip notes. A narrow pane stands the grid in one column in reading order.
//! The two boxes of one grid row get the height of the taller content.

use ratatui::text::Line;

use crate::{
    model::Adventure,
    tui::routes::{
        app::{App, DetailBox, GRID},
        draw::{below, forecast, pois},
    },
};

/// The cells of the border and of the padding on both sides of the text in a box.
const TEXT_INSET: u16 = 4;

/// A box in the column, with its place and its lines.
pub(super) struct Placed {
    pub(super) target: DetailBox,
    /// The first column of the box from the left edge of the pane, and its width.
    pub(super) x: u16,
    pub(super) width: u16,
    /// The first row of the box in the column, and its rows with the borders.
    pub(super) top: usize,
    pub(super) rows: usize,
    pub(super) lines: Vec<Line<'static>>,
    /// The line of the inner cursor in `lines`, while the user is inside the box.
    pub(super) cursor: Option<usize>,
}

impl Placed {
    /// The row after the box in the column.
    pub(super) const fn end(&self) -> usize {
        self.top + self.rows
    }
}

/// `true` when each column of the grid gets `SIDE_MIN_WIDTH` cells in a pane of `width` cells.
pub(super) fn grid(width: u16) -> bool {
    usize::from(width / 2) >= below::SIDE_MIN_WIDTH
}

/// The width of the text in a box of `width` cells.
pub(super) const fn text_width(width: u16) -> usize {
    width.saturating_sub(TEXT_INSET) as usize
}

/// The rows of the boxes from the top down: one box, or the two boxes of a grid row. The grid
/// comes from `GRID`, the table of the moves of the focus.
fn rows(grid: bool) -> Vec<Vec<DetailBox>> {
    if !grid {
        return DetailBox::ALL.iter().map(|&target| vec![target]).collect();
    }
    GRID.iter()
        .map(|&[left, right]| {
            if left == right {
                vec![left]
            } else {
                vec![left, right]
            }
        })
        .collect()
}

/// The boxes of `adventure` in a pane of `width` cells, from the row `top` of the column. The map
/// box takes `map_rows` rows, and the profile fits `below` rows.
pub(super) fn place(
    app: &App,
    adventure: &Adventure,
    width: u16,
    (top, map_rows, below): (usize, u16, usize),
) -> Vec<Placed> {
    let grid = grid(width);
    let mut placed = Vec::new();
    let mut top = top;
    for row in rows(grid) {
        let half = if row.len() == 2 { width / 2 } else { width };
        let cells: Vec<(DetailBox, u16, u16)> = row
            .iter()
            .enumerate()
            .map(|(index, &target)| {
                let x = if index == 0 { 0 } else { half };
                let cell_width = if index == 0 { half } else { width - half };
                (target, x, cell_width)
            })
            .collect();
        let contents: Vec<_> = cells
            .iter()
            .map(|&(target, _, cell_width)| {
                contents(app, adventure, target, (text_width(cell_width), below))
            })
            .collect();
        let rows = if row == [DetailBox::Map] {
            usize::from(map_rows)
        } else {
            contents
                .iter()
                .map(|(lines, _)| lines.len())
                .max()
                .unwrap_or_default()
                + 2
        };
        for ((target, x, cell_width), (lines, cursor)) in cells.into_iter().zip(contents) {
            placed.push(Placed {
                target,
                x,
                width: cell_width,
                top,
                rows,
                lines,
                cursor,
            });
        }
        top += rows;
    }
    placed
}

/// The lines of the box `target` in `width` cells of text, and the line of its inner cursor.
fn contents(
    app: &App,
    adventure: &Adventure,
    target: DetailBox,
    (width, below): (usize, usize),
) -> (Vec<Line<'static>>, Option<usize>) {
    let inside = app.inside_box() == Some(target);
    match target {
        DetailBox::Map => (Vec::new(), None),
        DetailBox::Elevation => (below::profile_lines(app, adventure, width, below), None),
        DetailBox::Pois(group) => {
            let count = app.poi_rows(adventure, group).len();
            let cursor = (inside && app.poi_cursor < count).then_some(app.poi_cursor);
            (
                pois::poi_lines(app, adventure, group, (width, below::text_lines)),
                cursor,
            )
        }
        DetailBox::Transport => (below::transport_lines(app, adventure, width), None),
        DetailBox::Areas => (below::area_lines(app, adventure, width), None),
        DetailBox::WaterGaps => (
            pois::water_gap_lines(app, adventure, (width, below::text_lines)),
            None,
        ),
        DetailBox::Forecast => (forecast::forecast_lines(app, adventure, width), None),
        DetailBox::Links => {
            let count = adventure.links.len();
            let cursor = (inside && app.link_cursor < count).then_some(app.link_cursor);
            (below::link_lines(adventure), cursor)
        }
        DetailBox::PackingList => (below::packing_lines(app, adventure), None),
        DetailBox::Notes => (below::note_lines(&adventure.notes, width), None),
        DetailBox::PostNotes => (below::note_lines(&adventure.post_notes, width), None),
    }
}
