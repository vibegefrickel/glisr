//! The pages of the sheet of an adventure, pure: the texts, the lines, the boxes and the map
//! pictures of each A4 page, in millimetres from the top left corner of the paper. The map pages
//! come first, one per section of the track (`sheet::sections`): its map with the numbers of the
//! POI rows, its caption and its elevation profile. The first page starts with the head, the way
//! there and back side by side, and the notes. The list pages follow (`lists`). The writer of
//! `sheet::pdf` hands the pages to krilla (`docs/SHEET-PLAN.md`).

mod lists;
mod profile;

use jiff::{Timestamp, tz::TimeZone};

use super::{
    content::{CREDIT_MM, Content, HEAD_MM, LINE_MM, NOTE_COLUMN, PAGE_MM, Row},
    sections::{MAP_WIDTH_MM, Section},
};
use crate::{
    map::tiles::MapFrame,
    model::Trip,
    tracks,
    tui::{routes::format, transport::format as transport_format},
};

/// The paper and its margin in millimetres.
pub(crate) const PAPER_MM: (f64, f64) = (210.0, 297.0);
pub(crate) const MARGIN_MM: f64 = 10.0;

/// The millimetres of one point of a font size.
const PT_MM: f64 = 25.4 / 72.0;

/// The font sizes in points: the rows, the name in the head, the line under it, the labels of
/// the map, and the small texts of the caption and the scales.
pub(super) const ROW_PT: f64 = 8.0;
const NAME_PT: f64 = 10.0;
const META_PT: f64 = 8.5;
const LABEL_PT: f64 = 6.0;
const SMALL_PT: f64 = 5.5;

/// The colours: black, the grey of a secondary text and the white ground of a label.
pub(super) const BLACK: [u8; 3] = [0, 0, 0];
pub(super) const GREY: [u8; 3] = [0x55, 0x55, 0x55];
const WHITE: [u8; 3] = [0xff, 0xff, 0xff];

/// The gap between two columns of the transport and of the lists.
const COLUMN_GAP_MM: f64 = 6.0;

/// The height of a map label, and the distance of its box from its POI.
const LABEL_MM: f64 = 2.4;
const LABEL_SHIFT_MM: f64 = 0.8;

/// The width of the frame of the map and of the border of a label.
const FRAME_MM: f64 = 0.3;
const LABEL_BORDER_MM: f64 = 0.2;

/// A box on the page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Area {
    pub(crate) left: f64,
    pub(crate) top: f64,
    pub(crate) width: f64,
    pub(crate) height: f64,
}

impl Area {
    /// The right edge.
    fn right(self) -> f64 {
        self.left + self.width
    }

    /// The bottom edge.
    fn bottom(self) -> f64 {
        self.top + self.height
    }

    /// `true` when `self` lies wholly inside `outer`.
    pub(crate) fn inside(self, outer: Self) -> bool {
        self.left >= outer.left
            && self.top >= outer.top
            && self.right() <= outer.right()
            && self.bottom() <= outer.bottom()
    }

    /// `true` when `self` and `other` share some space.
    pub(crate) fn overlaps(self, other: Self) -> bool {
        self.left < other.right()
            && other.left < self.right()
            && self.top < other.bottom()
            && other.top < self.bottom()
    }
}

/// One text of one line. `y` is its baseline, `size` its font size in points.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Text {
    pub(crate) x: f64,
    pub(crate) y: f64,
    pub(crate) size: f64,
    pub(crate) bold: bool,
    pub(crate) color: [u8; 3],
    pub(crate) string: String,
}

/// One thing that a page draws.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Mark {
    Text(Text),
    /// A line through `points`, `width` millimetres wide.
    Line {
        points: Vec<(f64, f64)>,
        width: f64,
        color: [u8; 3],
    },
    /// A box with an optional fill and a black border of `border` millimetres, none at 0.
    Rectangle {
        area: Area,
        fill: Option<[u8; 3]>,
        border: f64,
    },
    /// The map picture of the section `index`.
    Picture {
        index: usize,
        area: Area,
    },
}

/// One page of the sheet.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Page {
    pub(crate) marks: Vec<Mark>,
}

/// One map of the sheet: its frame for the labels and its credit. The writer holds the PNG.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Map {
    pub(crate) frame: MapFrame,
    pub(crate) credit: String,
}

/// What the sheet shows. The caller reads it from the store, the files of the track and the font.
pub(crate) struct Sheet<'a> {
    pub(crate) content: &'a Content<'a>,
    /// The distance and the elevation of each point of the track of the sheet.
    pub(crate) series: &'a [(f64, f64)],
    /// The sections of the map pages.
    pub(crate) sections: &'a [Section],
    /// The map of each section, `None` where no tile came.
    pub(crate) maps: &'a [Option<Map>],
    pub(crate) zone: &'a TimeZone,
    /// The advance of one glyph of the monospaced font, in shares of the font size.
    pub(crate) advance: f64,
}

/// The pages of the sheet: the map pages, the rest of long notes, then the list pages.
pub(crate) fn pages(sheet: &Sheet<'_>) -> Vec<Page> {
    let count = sheet.sections.len();
    let mut pages: Vec<Page> = sheet
        .sections
        .iter()
        .enumerate()
        .map(|(index, &section)| map_page(sheet, index, (section, index + 1 == count)))
        .collect();
    pages.extend(note_pages(sheet));
    pages.extend(lists::pages(sheet.content, sheet.advance));
    pages
}

/// The note lines that do not fit the first page, on pages of their own under the heading
/// `Notes (cont.)`, so the sheet prints the whole notes.
fn note_pages(sheet: &Sheet<'_>) -> Vec<Page> {
    let lines = sheet.content.note_lines();
    let rest = lines
        .get(sheet.content.first_note_lines()..)
        .unwrap_or_default();
    let per_page = tuilibr::cells::trunc_to_usize(PAGE_MM / LINE_MM).saturating_sub(1);
    rest.chunks(per_page.max(1))
        .map(|chunk| {
            let mut canvas = Canvas::new(sheet.advance);
            let size = note_size(&canvas);
            let heading = (MARGIN_MM, MARGIN_MM + LINE_MM * 0.8);
            canvas.text(heading, (ROW_PT, true, BLACK), "Notes (cont.)");
            for (index, line) in chunk.iter().enumerate() {
                let y = MARGIN_MM + (index as f64 + 1.8) * LINE_MM;
                canvas.text((MARGIN_MM, y), (size, false, BLACK), line);
            }
            canvas.page()
        })
        .collect()
}

/// The size of the notes: the size of the rows while `NOTE_COLUMN` characters fit the width.
fn note_size(canvas: &Canvas) -> f64 {
    ROW_PT.min(MAP_WIDTH_MM / canvas.width(NOTE_COLUMN, 1.0))
}

/// Collects the marks of one page and measures the monospaced texts.
pub(super) struct Canvas {
    pub(super) marks: Vec<Mark>,
    advance: f64,
}

impl Canvas {
    /// An empty page for a font with `advance`.
    pub(super) const fn new(advance: f64) -> Self {
        Self {
            marks: Vec::new(),
            advance,
        }
    }

    /// The width of `characters` glyphs at `size` points.
    pub(super) fn width(&self, characters: usize, size: f64) -> f64 {
        characters as f64 * self.advance * size * PT_MM
    }

    /// `text` cut with `…` to `room` millimetres at `size` points.
    pub(super) fn fit(&self, text: &str, room: f64, size: f64) -> String {
        let glyph = self.width(1, size);
        let most = if glyph > 0.0 {
            tuilibr::cells::trunc_to_usize(room / glyph)
        } else {
            usize::MAX
        };
        if text.chars().count() <= most {
            return text.to_owned();
        }
        let mut cut: String = text.chars().take(most.saturating_sub(1)).collect();
        if most > 0 {
            cut.push('…');
        }
        cut
    }

    /// Draws `text` from `x` on the baseline `y`.
    pub(super) fn text(
        &mut self,
        (x, y): (f64, f64),
        (size, bold, color): (f64, bool, [u8; 3]),
        text: &str,
    ) {
        if text.is_empty() {
            return;
        }
        self.marks.push(Mark::Text(Text {
            x,
            y,
            size,
            bold,
            color,
            string: text.to_owned(),
        }));
    }

    /// Draws `text` so that it ends at `right`.
    pub(super) fn right(
        &mut self,
        (right, y): (f64, f64),
        style: (f64, bool, [u8; 3]),
        text: &str,
    ) {
        let x = right - self.width(text.chars().count(), style.0);
        self.text((x, y), style, text);
    }

    /// Draws `text` with its middle at `middle`.
    pub(super) fn centre(
        &mut self,
        (middle, y): (f64, f64),
        style: (f64, bool, [u8; 3]),
        text: &str,
    ) {
        let x = middle - self.width(text.chars().count(), style.0) / 2.0;
        self.text((x, y), style, text);
    }

    /// Draws a line through `points`, `width` millimetres wide.
    pub(super) fn line(&mut self, points: Vec<(f64, f64)>, width: f64, color: [u8; 3]) {
        self.marks.push(Mark::Line {
            points,
            width,
            color,
        });
    }

    /// The page with the marks drawn so far.
    pub(super) fn page(self) -> Page {
        Page { marks: self.marks }
    }
}

/// One map page: on the first page the head, the transport and the notes, then the map of the
/// section, its caption and its profile. Every map ends at the same height of the page.
fn map_page(sheet: &Sheet<'_>, index: usize, (section, last): (Section, bool)) -> Page {
    let mut canvas = Canvas::new(sheet.advance);
    let height = if index == 0 {
        sheet.content.first_map_mm()
    } else {
        Content::map_mm()
    };
    let area = Area {
        left: MARGIN_MM,
        top: MARGIN_MM + Content::map_mm() - height,
        width: MAP_WIDTH_MM,
        height,
    };
    if index == 0 {
        head(&mut canvas, sheet.content);
        top(&mut canvas, sheet);
    }
    let map = sheet.maps.get(index).and_then(Option::as_ref);
    if let Some(map) = map {
        canvas.marks.push(Mark::Picture { index, area });
        labels(&mut canvas, sheet.content, map, (area, section, last));
    }
    canvas.marks.push(Mark::Rectangle {
        area,
        fill: None,
        border: FRAME_MM,
    });
    let caption = [
        page_number(index, sheet.sections.len()),
        Some(format!(
            "km {}–{}",
            tracks::km_number(tuilibr::cells::round_to_u32(section.from_m)),
            tracks::km_number(tuilibr::cells::round_to_u32(section.to_m))
        )),
        map.map(|map| map.credit.clone()),
    ];
    let caption: Vec<String> = caption.into_iter().flatten().collect();
    let caption = canvas.fit(&caption.join(" · "), MAP_WIDTH_MM, SMALL_PT);
    let baseline = area.bottom() + CREDIT_MM * 0.8;
    canvas.text((MARGIN_MM, baseline), (SMALL_PT, false, GREY), &caption);
    let profile_top = area.bottom() + CREDIT_MM + 1.0;
    profile::draw(&mut canvas, sheet, (section, last), profile_top);
    canvas.page()
}

/// `1/4` on a sheet of several pages, else nothing.
fn page_number(index: usize, count: usize) -> Option<String> {
    (count > 1).then(|| format!("{}/{count}", index + 1))
}

/// The head: the name in bold, then the dates, the region, the facets and the totals.
fn head(canvas: &mut Canvas, content: &Content<'_>) {
    let adventure = content.adventure;
    let mut meta = vec![format::adventure_dates(adventure)];
    meta.extend(adventure.region.clone());
    meta.push(format::facets(adventure));
    if let Some(track) = adventure.plan_track() {
        meta.push(tracks::summary(&track.stats));
    }
    let name = canvas.fit(&adventure.name, MAP_WIDTH_MM, NAME_PT);
    canvas.text((MARGIN_MM, MARGIN_MM + 3.6), (NAME_PT, true, BLACK), &name);
    let meta = canvas.fit(&meta.join(" · "), MAP_WIDTH_MM, META_PT);
    canvas.text((MARGIN_MM, MARGIN_MM + 7.6), (META_PT, false, BLACK), &meta);
}

/// The way there and the way back side by side under the head, then the notes across the page,
/// as many lines as fit above the map (`Content::first_note_lines`).
fn top(canvas: &mut Canvas, sheet: &Sheet<'_>) {
    let content = sheet.content;
    let (there, back) = content.trips;
    let half = (MAP_WIDTH_MM - COLUMN_GAP_MM) / 2.0;
    let mut y = MARGIN_MM + HEAD_MM;
    let ways = [("There", there), ("Back", back)]
        .into_iter()
        .filter_map(|(title, trip)| Some((title, trip?)));
    for (column, (title, trip)) in ways.enumerate() {
        let left = MARGIN_MM + column as f64 * (half + COLUMN_GAP_MM);
        trip_block(canvas, (left, y, half), title, trip, sheet.zone);
    }
    y += content.transport_lines() as f64 * LINE_MM;
    let notes = content.note_lines();
    if notes.is_empty() {
        return;
    }
    let row = (ROW_PT, false, BLACK);
    canvas.text(
        (MARGIN_MM, y + LINE_MM * 0.8),
        (ROW_PT, true, BLACK),
        "Notes",
    );
    let size = note_size(canvas);
    for line in notes.iter().take(content.first_note_lines()) {
        y += LINE_MM;
        canvas.text((MARGIN_MM, y + LINE_MM * 0.8), (size, row.1, row.2), line);
    }
}

/// The legs of `trip` from `left` and `top` in a column of `width`, one line each, under a
/// heading with the date and the places.
fn trip_block(
    canvas: &mut Canvas,
    (left, top, width): (f64, f64, f64),
    title: &str,
    trip: &Trip,
    zone: &TimeZone,
) {
    let date = trip
        .itinerary
        .departure
        .to_zoned_datetime(zone.clone())
        .strftime("%a %-d %b")
        .to_string();
    let heading = format!("{title} · {date} · {} → {}", trip.origin, trip.destination);
    let heading = canvas.fit(&heading, width, ROW_PT);
    let mut y = top + LINE_MM * 0.8;
    canvas.text((left, y), (ROW_PT, true, BLACK), &heading);
    let time = canvas.width(6, ROW_PT);
    for leg in &trip.itinerary.legs {
        y += LINE_MM;
        // The rule of the Transport tab: the places of the trip for `START` and `END`, the
        // minutes of a walk and the mark of a ride abroad.
        let row = transport_format::leg_row(leg, &trip.origin, &trip.destination, zone);
        let line = row.line;
        let room = width - 2.0 * time - canvas.width(line.chars().count() + 1, ROW_PT);
        let places = canvas.fit(&row.stops, room, ROW_PT);
        canvas.text((left, y), (ROW_PT, false, BLACK), &row.time);
        canvas.text((left + time, y), (ROW_PT, false, BLACK), &places);
        let after = left + time + canvas.width(places.chars().count() + 1, ROW_PT);
        canvas.text((after, y), (ROW_PT, false, GREY), &line);
        canvas.right(
            (left + width, y),
            (ROW_PT, false, BLACK),
            &clock(leg.arrival, zone),
        );
    }
}

/// The numbers of the rows on the map: a white box with a thin border right of the first POI of
/// each row. A label that leaves the map or covers another one stays out. The rows of the
/// section come first, so they win a crowded place.
fn labels(
    canvas: &mut Canvas,
    content: &Content<'_>,
    map: &Map,
    (area, section, last): (Area, Section, bool),
) {
    let on_section = |row: &&Row<'_>| section.holds(f64::from(row.at_m()), last);
    let ordered = content
        .rows
        .iter()
        .filter(on_section)
        .chain(content.rows.iter().filter(|row| !on_section(row)));
    let (width, height) = (f64::from(map.frame.width), f64::from(map.frame.height));
    let mut placed: Vec<Area> = Vec::new();
    for row in ordered {
        let Some(first) = row.pois.first() else {
            continue;
        };
        let (x, y) = map.frame.pixel(first.at);
        let number = row.number.to_string();
        let label = Area {
            left: area.left + x / width * area.width + LABEL_SHIFT_MM,
            top: area.top + y / height * area.height - LABEL_MM / 2.0,
            width: canvas.width(number.len(), LABEL_PT) + 0.8,
            height: LABEL_MM,
        };
        if !label.inside(area) || placed.iter().any(|other| other.overlaps(label)) {
            continue;
        }
        placed.push(label);
        canvas.marks.push(Mark::Rectangle {
            area: label,
            fill: Some(WHITE),
            border: LABEL_BORDER_MM,
        });
        let baseline = label.top + LABEL_MM * 0.78;
        canvas.text(
            (label.left + 0.4, baseline),
            (LABEL_PT, true, BLACK),
            &number,
        );
    }
}

/// The local clock time of `instant`.
fn clock(instant: Timestamp, zone: &TimeZone) -> String {
    tuilibr::time::clock(&instant.to_zoned_datetime(zone.clone()), false)
}

#[cfg(test)]
pub(crate) mod tests;
