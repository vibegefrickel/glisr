//! The place pane: the starred places on top with a line under them, then the other places. Only the
//! places under the line scroll. A short pane scrolls the whole list.

use jiff::Timestamp;
use ratatui::{Frame, layout::Rect, text::Span};
use tuilibr::cells;

use crate::{
    model::Place,
    tui::pictures::PictureCache,
    tui::weather::{
        app::{App, Mode, Pane, PlaceList},
        draw::icon::weather_icon,
        format,
        frame::{self, ENTRY_ROWS, EntryView, Pictures as _, display_width, spread},
    },
};

/// A pane with fewer rows lets the starred places scroll with the other places.
const SPLIT_FROM_ROWS: u16 = 7;

/// Draws the entries and stores the rows of each entry for the mouse. Returns the row of the
/// line under the starred places, if the pane has one.
pub(super) fn draw_places(
    frame: &mut Frame<'_>,
    app: &mut App,
    pictures: &mut PictureCache,
    area: Rect,
    now: Timestamp,
) -> Option<u16> {
    let pinned = pinned_rows(app.starred);
    let list = if is_compact(area.height, app.starred) {
        PlaceList::Compact
    } else {
        PlaceList::Split
    };
    if list != app.place_list {
        app.place_list = list;
        app.place_scroll = 0;
    }
    app.place_rows = if list == PlaceList::Compact {
        usize::from(area.height / ENTRY_ROWS)
    } else {
        usize::from(area.height.saturating_sub(pinned) / ENTRY_ROWS)
    }
    .max(1);
    app.keep_place_visible();
    app.mouse.layout.entries = draw_entries(frame, app, pictures, area, now);
    (list == PlaceList::Split && !area.is_empty()).then(|| area.y + pinned - 1)
}

/// The rows of the starred places and of the line under them.
fn pinned_rows(starred: usize) -> u16 {
    u16::try_from(starred)
        .unwrap_or(u16::MAX)
        .saturating_mul(ENTRY_ROWS)
        .saturating_add(1)
}

/// A pane without starred places, or without room for them, the line and one more place, shows one
/// scrolling list.
fn is_compact(height: u16, starred: usize) -> bool {
    starred == 0
        || height < SPLIT_FROM_ROWS
        || height < pinned_rows(starred).saturating_add(ENTRY_ROWS)
}

/// Returns the list index and the rows of each drawn entry, for the mouse.
fn draw_entries(
    frame: &mut Frame<'_>,
    app: &App,
    pictures: &mut PictureCache,
    inner: Rect,
    now: Timestamp,
) -> Vec<(usize, Rect)> {
    let slots: Vec<(usize, u16)> = if app.place_list == PlaceList::Compact {
        (app.place_scroll..app.order.len())
            .take(app.place_rows)
            .enumerate()
            .map(|(slot, index)| (index, cells::to_u16(slot) * ENTRY_ROWS))
            .collect()
    } else {
        let below = pinned_rows(app.starred);
        let starred = (0..app.starred).map(|index| (index, cells::to_u16(index) * ENTRY_ROWS));
        let others = (app.starred + app.place_scroll..app.order.len())
            .take(app.place_rows)
            .enumerate()
            .map(|(slot, index)| (index, below + cells::to_u16(slot) * ENTRY_ROWS));
        starred.chain(others).collect()
    };
    let mut entries = Vec::with_capacity(slots.len());
    for (index, offset) in slots {
        let rect = Rect {
            y: inner.y.saturating_add(offset),
            height: ENTRY_ROWS,
            ..inner
        }
        .intersection(inner);
        if rect.is_empty() {
            continue;
        }
        draw_place_entry(frame, app, &mut *pictures, index, rect, now);
        entries.push((index, rect));
    }
    entries
}

/// Two rows beside the icon box. The first row shows the title, and at the right edge the
/// current temperature with the maximum and the minimum of today. The second row shows the
/// coordinates, and at the right edge the rain sum of today.
fn draw_place_entry(
    frame: &mut Frame<'_>,
    app: &App,
    pictures: &mut PictureCache,
    index: usize,
    area: Rect,
    now: Timestamp,
) {
    let Some(place) = app.place_at(index) else {
        return;
    };
    let forecast = app.forecast(place);
    let current = forecast.map(|forecast| &forecast.current);
    let mut icon = weather_icon(pictures, current.map(format::current_condition));
    // Under the help box, the pictures lie under the cells, so the ground would hide the icon.
    let selected = index == app.place_cursor && app.mode() != Mode::Help;
    let focused = app.pane == Pane::Places;
    // The text starts one column after the box, as in `frame::draw_entry`.
    let box_columns = if current.is_none() {
        0
    } else if icon.shows_pictures() {
        frame::square_columns(icon.cell_size(), ENTRY_ROWS)
    } else {
        frame::GLYPH_COLUMNS
    }
    .min(area.width);
    let used = if box_columns == 0 { 0 } else { box_columns + 1 };
    let width = usize::from(area.width.saturating_sub(used));
    let secondary = frame::secondary(selected);
    let today = forecast.and_then(|forecast| forecast.days.get(format::today_index(forecast, now)));
    let temperatures = current.map(|current| {
        let temperature = current.temperature.map(format::temperature);
        match (temperature, today) {
            (Some(temperature), Some(day)) => {
                format!("{temperature}  {}", format::day_temperatures(day))
            }
            (Some(temperature), None) => temperature,
            (None, Some(day)) => format::day_temperatures(day),
            (None, None) => String::new(),
        }
    });
    let today = today.map(format::day_rain);
    let view = EntryView {
        name: first_row(&place.title(), temperatures, width),
        faint: forecast.is_some_and(|forecast| format::is_old(forecast.fetched_at, now)),
        count: 0,
        second_row: (
            vec![Span::styled(
                coordinates(place, today.as_deref(), width),
                secondary,
            )],
            today
                .map(|summary| Span::styled(summary, secondary))
                .into_iter()
                .collect(),
        ),
        selected,
        focused,
    };
    frame::draw_entry(frame, &mut icon, view, area);
}

/// The title and the temperatures at the right edge, as one name for `EntryView`. The title
/// gets the cut, never the temperatures.
fn first_row(title: &str, temperature: Option<String>, width: usize) -> String {
    let Some(temperature) = temperature else {
        return title.to_owned();
    };
    spread(
        vec![Span::raw(title.to_owned())],
        vec![Span::raw(temperature)],
        width,
    )
    .spans
    .iter()
    .map(|span| span.content.as_ref())
    .collect()
}

/// The coordinates with 4 decimals, or with 2 decimals when the row is too narrow for them and
/// the rain of today.
fn coordinates(place: &Place, summary: Option<&str>, width: usize) -> String {
    let full = format::coordinates(place.latitude, place.longitude, 4);
    let right = summary.map_or(0, |summary| display_width(summary) + 1);
    if display_width(&full) + right <= width {
        full
    } else {
        format::coordinates(place.latitude, place.longitude, 2)
    }
}
