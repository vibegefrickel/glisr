//! The popup of the POI in the centre of the map after Enter: its name, its category, the km and
//! the distance from the track, then its facts (`pois::facts`). It draws into the buffer of the
//! whole map, next to the centre, so it scrolls with the map. The tile map lies under the cells
//! (`PictureCache::place_map`), so the ground of the popup covers the picture, and the map stays
//! visible around it.

use ratatui::{
    Frame,
    layout::{Margin, Rect},
    style::{Color, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Clear, Paragraph},
};

use crate::{
    model::{Adventure, Poi},
    pois::facts::{self, Fact},
    tui::{
        frame::{self, display_width, truncate_width},
        routes::{app::App, draw::pois::group_color},
    },
};

/// The widest popup in cells, with its borders and its padding.
const WIDEST: u16 = 44;

/// The cells of the borders and the padding on both sides of the text.
const EDGES: u16 = 4;

/// The pointer from the popup to the POI: its cell and its arrow.
type Pointer = (u16, u16, &'static str);

/// The ground of the popup: the ground of the terminal as an explicit colour, else the black of
/// the palette. Only a ground other than the default covers the picture under the cells.
fn ground() -> Color {
    frame::ground().unwrap_or(Color::Black)
}

/// Draws the popup of the POI of Enter into `area`, the whole map. Nothing after a pan or a
/// zoom at the pointer, because the POI then leaves the centre.
pub(super) fn draw_popup(frame: &mut Frame<'_>, app: &App, adventure: &Adventure, area: Rect) {
    let Some(poi) = centred_poi(app, adventure) else {
        return;
    };
    let series = app
        .shown_pois(adventure)
        .zip(app.shapes.get(&adventure.id))
        .and_then(|((kind, _), shapes)| shapes.get(kind))
        .map_or(&[][..], |shape| shape.series.as_slice());
    let all: Vec<&Poi> = app
        .shown_pois(adventure)
        .map_or_else(Vec::new, |(_, pois)| pois.iter().collect());
    let lines = popup_lines(poi, &facts::facts(poi, &all, series));
    let name = poi.name.as_deref().unwrap_or_else(|| poi.category.short());
    let Some((popup, pointer)) = place(area, &lines, display_width(name) + 2) else {
        return;
    };
    // A cut name keeps one space before the right corner, as on the left.
    let room = usize::from(popup.width.saturating_sub(EDGES));
    let title = format!(" {} ", truncate_width(name, room));
    let color = group_color(poi.category.group());
    let ground = Style::new().bg(ground());
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(color))
        .title(title)
        .style(ground);
    let text = block.inner(popup).inner(Margin::new(1, 0));
    frame.render_widget(Clear, popup);
    frame.render_widget(block, popup);
    frame.render_widget(Paragraph::new(lines).style(ground), text);
    if let Some((x, y, symbol)) = pointer
        && let Some(cell) = frame.buffer_mut().cell_mut((x, y))
    {
        cell.set_symbol(symbol).set_fg(color);
    }
}

/// The POI of Enter while it is in the centre of the map: no pan and no centre of a zoom at the
/// pointer.
fn centred_poi<'a>(app: &App, adventure: &'a Adventure) -> Option<&'a Poi> {
    let focus = app.focus_of(adventure.id)?;
    if app.map_view.centre.is_some() || app.map_view.pan != (0, 0) {
        return None;
    }
    let (_, pois) = app.shown_pois(adventure)?;
    pois.iter().find(|poi| poi.osm_id == focus.osm_id)
}

/// The lines of the popup: the category in the colour of its group with the km and the distance
/// from the track, then one line per fact with the labels in one column.
fn popup_lines(poi: &Poi, facts: &[Fact]) -> Vec<Line<'static>> {
    let place = format!(
        " · km {:.1} · {} m off",
        f64::from(poi.at_m) / 1000.0,
        poi.off_m
    );
    let head = Line::from(vec![
        Span::styled(
            poi.category.short(),
            Style::new().fg(group_color(poi.category.group())),
        ),
        Span::styled(place, frame::note()),
    ]);
    let column = facts
        .iter()
        .map(|fact| display_width(fact.label))
        .max()
        .unwrap_or_default();
    let rows = facts.iter().map(|fact| {
        Line::from(vec![
            Span::styled(format!("{:<column$}  ", fact.label), frame::note()),
            Span::raw(fact.value.clone()),
        ])
    });
    std::iter::once(head).chain(rows).collect()
}

/// The cells of the popup in `area` and its pointer to the centre: right of the centre, else
/// left of it, else below it without a pointer. `None` when fewer than 3 rows or `EDGES` + 1
/// cells fit.
fn place(area: Rect, lines: &[Line<'_>], title: usize) -> Option<(Rect, Option<Pointer>)> {
    let content = lines.iter().map(Line::width).chain([title]).max()?;
    let width = tuilibr::cells::to_u16(content)
        .saturating_add(EDGES)
        .min(WIDEST)
        .min(area.width);
    let height = tuilibr::cells::to_u16(lines.len())
        .saturating_add(2)
        .min(area.height);
    if height < 3 || width <= EDGES {
        return None;
    }
    let (x, y) = (area.x + area.width / 2, area.y + area.height / 2);
    let top = y
        .saturating_sub(height / 2)
        .clamp(area.y, area.bottom() - height);
    if x + 2 + width <= area.right() {
        let popup = Rect::new(x + 2, top, width, height);
        return Some((popup, Some((x + 1, y, "◀"))));
    }
    if x > area.x + width {
        let popup = Rect::new(x - 1 - width, top, width, height);
        return Some((popup, Some((x - 1, y, "▶"))));
    }
    let below = (y + 1).min(area.bottom().saturating_sub(3));
    let height = height.min(area.bottom() - below);
    let left = area.x + (area.width - width) / 2;
    Some((Rect::new(left, below, width, height), None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(width: usize, count: usize) -> Vec<Line<'static>> {
        vec![Line::raw("x".repeat(width)); count]
    }

    #[test]
    fn the_popup_sits_right_of_the_centre_else_left_else_below() {
        let area = Rect::new(10, 0, 60, 20);
        let (popup, pointer) = place(area, &lines(16, 4), 8).unwrap();
        assert_eq!(popup, Rect::new(42, 7, 20, 6));
        assert_eq!(pointer, Some((41, 10, "◀")));
        // A popup that does not fit right of the centre goes left of it.
        let narrow = Rect::new(0, 0, 50, 20);
        let (popup, pointer) = place(narrow, &lines(20, 4), 8).unwrap();
        assert_eq!((popup.x, popup.right()), (0, 24));
        assert_eq!(pointer, Some((24, 10, "▶")));
        // Neither side holds it: it goes below the centre, cut at the bottom.
        let (popup, pointer) = place(Rect::new(0, 0, 30, 12), &lines(24, 8), 8).unwrap();
        assert_eq!(popup, Rect::new(1, 7, 28, 5));
        assert_eq!(pointer, None);
        // The width stops at `WIDEST`, and a tiny map gets no popup.
        let (popup, _) = place(Rect::new(0, 0, 200, 40), &lines(90, 2), 8).unwrap();
        assert_eq!(popup.width, WIDEST);
        assert_eq!(place(Rect::new(0, 0, 60, 2), &lines(16, 4), 8), None);
    }
}
