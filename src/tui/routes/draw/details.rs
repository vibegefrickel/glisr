//! The details pane: the header of the selected adventure with its icon and a rule under it, then
//! a column with the framed boxes (`boxes`). The column scrolls, so a tall map hides nothing. The
//! header stays, because Kitty cannot clip its picture. The focused box gets the accent border.
//! The map scrolls row by row as the text does: the picture shows its rows in view with a crop.

use jiff::SignedDuration;
use ratatui::{
    Frame,
    buffer::Buffer,
    layout::{Margin, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Paragraph, Widget},
};

use crate::{
    model::{Adventure, TrackKind},
    tui::{
        clock::Clock,
        frame::{self, HEADER_ROWS, lines::rule, spread},
        pictures::PictureCache,
        routes::{
            app::{App, DetailBox, Pane},
            draw::{
                activity_icon, below,
                boxes::{self, Placed},
                forecast,
                map::{self, Credit, Legend},
                track_style,
            },
            format,
        },
        transport::format as transport_format,
    },
};

/// The rows that the column keeps below the header of 4 rows. A lower pane gets the short header.
const BELOW_MIN_ROWS: u16 = 3;
/// The lowest pane with the header of 4 rows: the header, its rule and the rows below.
const FULL_MIN_HEIGHT: u16 = HEADER_ROWS + 1 + BELOW_MIN_ROWS;
/// The narrowest pane with the header of 4 rows. `frame::draw_header` needs 12 columns for the
/// picture, 2 columns around it and 10 columns for the text.
const FULL_MIN_WIDTH: u16 = 24;

/// The map box needs four rows of dots and its two borders.
const MAP_MIN_ROWS: u16 = 6;

/// The rows that the map keeps before the profile below it shrinks.
const MAP_KEEP_ROWS: u16 = 12;

/// The rows of the map box in a pane of `height` rows with `rest` rows below the header. The
/// profile below the map takes `full` rows first, and the map takes the rest, two thirds of the
/// pane at most. Only a map below `MAP_KEEP_ROWS` rows takes rows from the profile, until the
/// profile has its `least` rows. A short pane gets the map box of `MAP_MIN_ROWS` rows, and the
/// column scrolls.
pub(super) fn map_rows(height: u16, rest: u16, (full, least): (u16, u16)) -> u16 {
    let first = rest.saturating_sub(full);
    let kept = MAP_KEEP_ROWS.min(rest.saturating_sub(least));
    let rows = first.max(kept).min(height * 2 / 3);
    rows.max(MAP_MIN_ROWS)
}

/// Draws the pane and returns the row of the rule under the header, if it shows. The year of
/// `clock` goes into the attribution of basemap.de.
pub(super) fn draw_details(
    frame: &mut Frame<'_>,
    app: &mut App,
    pictures: &mut PictureCache,
    clock: &Clock,
    area: Rect,
) -> Vec<u16> {
    app.detail_lines = 0;
    // shortcut: the draw clones the selected adventure with all its POIs, because the column needs
    // `&mut App` while it reads the adventure, and `boxes::place` builds the lines of every box,
    // because their heights decide the layout. Both grow with the POIs of the track. If a profile
    // shows them, keep the POIs of a track behind an `Arc` and cache the lines per draw state.
    let Some(adventure) = app.selected().cloned() else {
        let text = if app.adventures.is_empty() {
            "No adventures yet. a adds one, and `glisr route import <file.gpx> --planned` adds one with a track."
        } else {
            "No adventure matches the filter. Esc clears it."
        };
        frame.render_widget(Paragraph::new(text).style(frame::note()), text_area(area));
        return Vec::new();
    };
    let Some((header_rule, below, full)) = draw_header(frame, app, pictures, &adventure, area)
    else {
        return Vec::new();
    };
    draw_column(frame, app, pictures, clock, &adventure, (below, full));
    vec![header_rule]
}

/// The area of the text: one cell of margin on each side.
fn text_area(area: Rect) -> Rect {
    Rect {
        x: area.x.saturating_add(1).min(area.right()),
        width: area.width.saturating_sub(2),
        ..area
    }
}

/// Draws the header of the adventure as the header of a Gear list: the icon of the activity,
/// the name with the dates and the region, the facets and the tracks. A low or narrow pane gets the
/// short header of one row. Returns the row of the rule under it, the area below the rule, and
/// `true` for the full header.
fn draw_header(
    frame: &mut Frame<'_>,
    app: &App,
    pictures: &mut PictureCache,
    adventure: &Adventure,
    area: Rect,
) -> Option<(u16, Rect, bool)> {
    if area.width >= FULL_MIN_WIDTH && area.height >= FULL_MIN_HEIGHT {
        let mut icon = activity_icon(pictures, adventure.activity);
        let dimmed = app.pane != Pane::Details;
        let areas = frame::draw_header(frame, Some(&mut icon), area, FULL_MIN_HEIGHT, dimmed);
        if let Some(areas) = areas
            && !areas.single_row
        {
            // The text keeps one cell to the border, as the legend in the column does.
            let text = Rect {
                width: areas.text.width.saturating_sub(1),
                ..areas.text
            };
            let lines = title_lines(app, adventure, usize::from(text.width));
            frame.render_widget(Paragraph::new(lines), text);
            return Some((areas.below.y.saturating_sub(1), areas.below, true));
        }
    }
    draw_short_header(frame, adventure, area).map(|(rule, below)| (rule, below, false))
}

/// The header of one row: the name with the dates and the region, and the rule under it. `None`
/// when the pane has no room for the rule.
fn draw_short_header(
    frame: &mut Frame<'_>,
    adventure: &Adventure,
    area: Rect,
) -> Option<(u16, Rect)> {
    if area.height < 2 || area.width == 0 {
        return None;
    }
    let text = text_area(Rect { height: 1, ..area });
    let line = spread(name_line(adventure), Vec::new(), usize::from(text.width));
    frame.render_widget(Paragraph::new(line), text);
    let rule_y = area.y + 1;
    rule(
        frame.buffer_mut(),
        Rect {
            y: rule_y,
            height: 1,
            ..area
        },
    );
    Some((
        rule_y,
        Rect {
            y: area.y + 2,
            height: area.height - 2,
            ..area
        },
    ))
}

/// The rows of the full header: the name with the dates and the region, the facets, and one row
/// per track. The 4 rows of the header hold them, so the map follows the header directly. The
/// status shows nowhere, because the list groups the adventures by it.
fn title_lines(app: &App, adventure: &Adventure, width: usize) -> Vec<Line<'static>> {
    let mut lines = vec![
        spread(name_line(adventure), Vec::new(), width),
        facets_line(app, adventure),
    ];
    lines.extend(track_lines(adventure, width));
    lines
}

/// The name, then the dates and the region of the adventure.
fn name_line(adventure: &Adventure) -> Vec<Span<'static>> {
    let region = adventure
        .region
        .as_ref()
        .map_or_else(String::new, |region| format!(" · {region}"));
    let dates = format::adventure_dates(adventure);
    vec![
        Span::styled(adventure.name.clone(), bold()),
        Span::styled(format!(" · {dates}{region}"), frame::note()),
    ]
}

/// The facets of the adventure (the activity, the length and the group), then the
/// base weight of the packing list, the time of the transport there and back, and the weather of
/// its days. A missing value leaves its part out.
fn facets_line(app: &App, adventure: &Adventure) -> Line<'static> {
    let base = app
        .packing_list(adventure)
        .map(|list| format!("base {}", list.base));
    let transport = app.transport(adventure.id).map(|transport| {
        let back = transport.back.iter().map(|trip| trip.itinerary.duration());
        let total = std::iter::once(transport.there.itinerary.duration())
            .chain(back)
            .fold(SignedDuration::ZERO, SignedDuration::saturating_add);
        format!("transport {}", transport_format::duration(total))
    });
    let parts: Vec<String> = std::iter::once(format::facets(adventure))
        .chain(base)
        .chain(transport)
        .chain(forecast::summary(app, adventure))
        .collect();
    Line::from(Span::styled(parts.join(" · "), frame::note()))
}

/// The style of the name.
const fn bold() -> Style {
    Style::new().add_modifier(Modifier::BOLD)
}

/// Draws the column below the header: below the short header the facets and the rows of
/// the tracks, then the boxes. Inside the Map box, the map fills the pane below the header. The credit of the BfN and the attribution of the map end the
/// column after one free row, and they scroll with it. Kitty cannot clip a picture, so the map
/// draws its rows in view into the frame of its box after the rest.
fn draw_column(
    frame: &mut Frame<'_>,
    app: &mut App,
    pictures: &mut PictureCache,
    clock: &Clock,
    adventure: &Adventure,
    (area, full_header): (Rect, bool),
) {
    let text_area = text_area(area);
    let header = header_lines(app, adventure, usize::from(text_area.width), full_header);
    let rest = area
        .height
        .saturating_sub(tuilibr::cells::to_u16(header.len()));
    let (full, least) = below::profile_reserve(adventure, boxes::text_width(area.width));
    let map_rows = map_rows(
        area.height,
        rest,
        (
            tuilibr::cells::to_u16(full) + 2,
            tuilibr::cells::to_u16(least) + 2,
        ),
    );
    let below_rows = usize::from(rest.saturating_sub(map_rows + 2));
    // Inside the map, the map box takes every row below the header. The profile keeps its rows.
    let map_rows = if app.inside_box() == Some(DetailBox::Map) {
        rest.max(MAP_MIN_ROWS)
    } else {
        map_rows
    };
    app.detail_grid = boxes::grid(area.width);
    let placed = boxes::place(
        app,
        adventure,
        area.width,
        (header.len(), map_rows, below_rows),
    );
    let ends = Ends::after(
        placed.last().map_or(header.len(), Placed::end),
        pictures.shows_pictures(),
    );
    let scroll = scroll_column(app, &placed, ends.len, usize::from(area.height));
    // The column holds only the rows in view: its row 0 is the line `scroll`.
    let in_view = usize::from(area.height).min(ends.len.saturating_sub(scroll));
    let height = tuilibr::cells::to_u16(in_view);
    let mut column = Buffer::empty(Rect {
        y: 0,
        height,
        ..area
    });
    draw_lines(
        &mut column,
        &header,
        scroll,
        Rect {
            y: 0,
            height,
            ..text_area
        },
    );
    for each in &placed {
        draw_box(&mut column, app, each, (area.x, scroll));
    }
    let buffer = frame.buffer_mut();
    for (row, y) in (0..column.area.height).zip(area.top()..area.bottom()) {
        for x in area.left()..area.right() {
            if let (Some(from), Some(to)) = (column.cell((x, row)), buffer.cell_mut((x, y))) {
                *to = from.clone();
            }
        }
    }
    app.mouse.layout.boxes = placed
        .iter()
        .filter_map(|each| Some((each.target, visible(each, area, scroll)?)))
        .collect();
    let Some(map_box) = placed.first() else {
        return;
    };
    let row_of = |line: usize| {
        line.checked_sub(scroll)
            .filter(|&row| row < usize::from(area.height))
            .map(|row| area.y + tuilibr::cells::to_u16(row))
    };
    let (credit, legend) = draw_map_rows(
        frame,
        app,
        pictures,
        clock,
        adventure,
        (map_box, area, scroll),
        ends.credit.is_some(),
    );
    if let Some(y) = row_of(map_box.end().saturating_sub(1)) {
        let border = Rect {
            x: area.x + map_box.x,
            y,
            width: map_box.width,
            height: 1,
        };
        legend.draw(frame, border);
    }
    if let (Some(credit), Some(y)) = (credit, ends.credit.and_then(row_of)) {
        credit.draw(
            frame,
            Rect {
                y,
                height: 1,
                ..area
            },
        );
    }
}

/// The rows after the last box: a free row and the credit row of the map, when it shows.
struct Ends {
    credit: Option<usize>,
    /// The rows of the whole column.
    len: usize,
}

impl Ends {
    /// The ends after the row `end` of the last box.
    fn after(end: usize, credit: bool) -> Self {
        let credit = credit.then_some(end + 1);
        let len = credit.map_or(end, |row| row + 1);
        Self { credit, len }
    }
}

/// Draws the rows in view of `placed`, with its frame, its title and its lines, into the
/// `column` of the rows from `scroll`. The focused box gets the accent border, the others a dim
/// border. The line of the inner cursor gets the selection. A box cut at the top or at the bottom
/// draws into a piece with one border row more on that side, and the copy leaves that row out.
fn draw_box(column: &mut Buffer, app: &App, placed: &Placed, (left, scroll): (u16, usize)) {
    let first = scroll.saturating_sub(placed.top);
    let last = (scroll + usize::from(column.area.height))
        .saturating_sub(placed.top)
        .min(placed.rows);
    if first >= last {
        return;
    }
    let above = usize::from(first > 0);
    let below = usize::from(last < placed.rows);
    let mut piece = Buffer::empty(Rect {
        x: left + placed.x,
        y: 0,
        width: placed.width,
        height: tuilibr::cells::to_u16(last - first + above + below),
    });
    let focused = app.focused_box() == Some(placed.target);
    let whole = piece.area;
    let inner =
        frame::pane_box(&mut piece, whole, placed.target.title(), focused).inner(Margin::new(1, 0));
    // The row `first` of the box holds the line `first - 1`, after the top border.
    let skip = first.saturating_sub(1);
    let mut lines: Vec<Line<'static>> = placed
        .lines
        .iter()
        .skip(skip)
        .take(usize::from(inner.height))
        .cloned()
        .collect();
    let cursor = placed.cursor.and_then(|line| line.checked_sub(skip));
    if let Some(line) = cursor.and_then(|line| lines.get_mut(line)) {
        // Each span, because the colour of a span wins over the style of its line.
        for span in &mut line.spans {
            span.style = span.style.patch(frame::selection());
        }
    }
    Paragraph::new(lines).render(inner, &mut piece);
    for row in 0..last - first {
        let (from, to) = (
            tuilibr::cells::to_u16(above + row),
            tuilibr::cells::to_u16(placed.top + first + row - scroll),
        );
        for x in piece.area.left()..piece.area.right() {
            if let (Some(cell), Some(target)) = (piece.cell((x, from)), column.cell_mut((x, to))) {
                *target = cell.clone();
            }
        }
    }
}

/// The cells of `placed` on the screen in the pane `area` at `scroll`. `None` when no row
/// shows.
fn visible(placed: &Placed, area: Rect, scroll: usize) -> Option<Rect> {
    let first = placed.top.max(scroll);
    let last = placed.end().min(scroll + usize::from(area.height));
    (first < last).then(|| Rect {
        x: area.x + placed.x,
        y: area.y + tuilibr::cells::to_u16(first - scroll),
        width: placed.width,
        height: tuilibr::cells::to_u16(last - first),
    })
}

/// Draws the rows of the map in view inside the frame of `map_box`. A map out of view still
/// draws without a row when the column ends with the attribution, so the attribution comes.
/// Returns the attribution of the tile map and the legend of the bottom border.
fn draw_map_rows(
    frame: &mut Frame<'_>,
    app: &mut App,
    pictures: &mut PictureCache,
    clock: &Clock,
    adventure: &Adventure,
    (map_box, area, scroll): (&Placed, Rect, usize),
    credit: bool,
) -> (Option<Credit>, Legend) {
    let map = map_box.top + 1..map_box.end().saturating_sub(1);
    app.map_view.drawn = None;
    let shown = map.start.max(scroll)..map.end.min(scroll + usize::from(area.height));
    if shown.is_empty() && !credit {
        return (None, Legend::default());
    }
    let window = map::Window {
        rows: tuilibr::cells::to_u16(map.len()),
        cut: tuilibr::cells::to_u16(shown.start.min(map.end) - map.start),
        area: Rect {
            x: area.x + 1,
            y: area.y + tuilibr::cells::to_u16(shown.start.saturating_sub(scroll)).min(area.height),
            width: area.width.saturating_sub(2),
            height: tuilibr::cells::to_u16(shown.len()),
        },
    };
    let drawn_map = map::draw_map(
        frame,
        app,
        pictures,
        adventure,
        window,
        clock.zone.to_datetime(clock.now).year(),
    );
    if shown.is_empty() {
        // `=` and `-` act only on a map in view.
        app.map_view.drawn = None;
    }
    drawn_map
}

/// Keeps the scroll of the column of `len` rows in its range, and shows the focused box after a
/// move: its top when it is taller than the rows. Inside the POIs or the links, the line of the
/// inner cursor shows. The map also shows the lines above it. The result is the scroll of this
/// draw.
fn scroll_column(app: &mut App, placed: &[Placed], len: usize, rows: usize) -> usize {
    let rows = rows.max(1);
    let last = len.saturating_sub(rows);
    app.detail_rows = rows;
    app.detail_lines = last + rows;
    let mut scroll = app.detail_scroll;
    if std::mem::take(&mut app.detail_follow)
        && let Some(focused) = placed.iter().find(|each| each.target == app.detail_box)
    {
        let (top, height) = match focused.cursor {
            Some(line) => (focused.top + 1 + line, 1),
            None if focused.target == DetailBox::Map => (0, focused.end()),
            None => (focused.top, focused.rows),
        };
        scroll = if height > rows || top < scroll {
            top
        } else {
            scroll.max((top + height).saturating_sub(rows))
        };
    }
    scroll = scroll.min(last);
    app.detail_scroll = scroll;
    scroll
}

/// Draws `lines` from the line `skip` into `area` of `buffer`, one line per row.
fn draw_lines(buffer: &mut Buffer, lines: &[Line<'static>], skip: usize, area: Rect) {
    if area.height == 0 {
        return;
    }
    let visible: Vec<Line<'static>> = lines
        .iter()
        .skip(skip)
        .take(usize::from(area.height))
        .cloned()
        .collect();
    Paragraph::new(visible).render(area, buffer);
}

/// The top of the column. The full header holds these rows, so the column starts with the map.
/// Below the short header, the facets and the rows of the tracks come first.
fn header_lines(
    app: &App,
    adventure: &Adventure,
    width: usize,
    full_header: bool,
) -> Vec<Line<'static>> {
    if full_header {
        return Vec::new();
    }
    std::iter::once(facets_line(app, adventure))
        .chain(track_lines(adventure, width))
        .collect()
}

/// One row per track, with the mark of its style on the map.
fn track_lines(adventure: &Adventure, width: usize) -> Vec<Line<'static>> {
    let top = adventure.top_track();
    [TrackKind::Planned, TrackKind::Tracked]
        .into_iter()
        .filter_map(|kind| {
            let row = format::track_row(kind, adventure)?;
            let mark = Span::styled("━ ", track_style(kind, top == Some(kind)));
            Some(spread(vec![mark, Span::raw(row)], Vec::new(), width))
        })
        .collect()
}
