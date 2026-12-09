//! The A4 sheet of an adventure as one HTML file, pure. The map pages come first, one per
//! section of the track (`sheet::sections`): its map with the numbers of the POI rows and its
//! elevation profile. The first page starts with the head, the way there and back side by side,
//! and the notes. The list pages follow with every row of the track in the order Water, Water
//! gaps, Food and resupply, Stay and go, in two columns. Each row has one line, and no list is cut
//! (`docs/SHEET-PLAN.md`).

mod profile;

use jiff::{Timestamp, tz::TimeZone};

use super::sections::Section;
use crate::{
    map::{Pin, tiles::MapFrame},
    model::{Adventure, Poi, PoiGroup, Track, Trip},
    pois::facts,
    tracks,
    tui::routes::format,
};

/// The groups that the sheet lists and draws, in the order of the lists.
const PRINTED: [PoiGroup; 3] = [PoiGroup::Water, PoiGroup::Food, PoiGroup::StayAndGo];

/// A row shows the distance from the track from this many metres.
const FAR_M: u32 = 200;

/// The least distance between two map labels, in shares of the map: about 4 mm across.
const LABEL_GAP: (f64, f64) = (0.022, 0.04);

/// The characters of one line of the notes across the page.
const NOTE_COLUMN: usize = 120;

/// The heights in millimetres: a page inside the margins, one line of 8 pt, the head, the
/// profile and the credit line under a map.
const PAGE_MM: f64 = 265.0;
const LINE_MM: f64 = 3.53;
const HEAD_MM: f64 = 9.0;
const PROFILE_MM: f64 = 30.0;
const CREDIT_MM: f64 = 3.0;

/// The least height of the map on the first page, under a long transport and long notes.
const FIRST_MAP_MIN_MM: f64 = 80.0;

/// The lines of one list column, and the columns of a list page: two, so each row has room
/// for its distance from the track.
const COLUMN_LINES: usize = 74;
const COLUMNS: usize = 2;

/// The style of the pages: A4 with the margins of Safari. The heights belong to the constants
/// above.
const STYLE: &str = "@page { size: A4; margin: 12mm }
* { box-sizing: border-box }
body { margin: 0; font: 8pt/1.25 'Berkeley Mono', 'SF Mono', Menlo, monospace; color: #000 }
.page { width: 186mm; height: 265mm; overflow: hidden; break-after: page }
.page:last-child { break-after: auto }
.head { font-size: 8.5pt; line-height: 1.3; height: 9mm; overflow: hidden }
.head b { font-size: 10pt }
.map { position: relative; width: 186mm; border: 0.3mm solid #000; overflow: hidden }
.map img { display: block; width: 100%; height: 100% }
.label { position: absolute; transform: translate(0.8mm, -50%); background: #fff; border: 0.2mm solid #000; padding: 0 0.4mm; font-size: 6pt; font-weight: bold; line-height: 1.1 }
.credit { font-size: 5.5pt; color: #555; height: 3mm; white-space: nowrap; overflow: hidden }
.top { display: grid; grid-template-columns: 1fr 1fr; gap: 0 6mm }
.columns { display: flex; gap: 6mm }
.column { flex: 0 0 90mm; min-width: 0 }
h3 { font-size: inherit; margin: 0.8em 0 0 }
h3:first-child { margin-top: 0 }
.r { display: flex; gap: 1.2mm; white-space: nowrap; overflow: hidden }
.r .n { font-weight: bold; min-width: 2.6em; text-align: right; flex-shrink: 0 }
.r .k { min-width: 3.4em; text-align: right; flex-shrink: 0 }
.r .far { flex-shrink: 0 }
.r .t { flex: 1; overflow: hidden; text-overflow: ellipsis }
.dim { color: #555 }
.notes { white-space: pre-wrap }
.profile { position: relative; height: 28mm; margin: 1mm 0 1mm 9mm }
.profile svg { display: block; width: 100%; height: 24mm }
.profile .y { position: absolute; left: -9mm; width: 8mm; text-align: right; transform: translateY(-50%); font-size: 5.5pt }
.profile .x { position: absolute; top: 24.4mm; transform: translateX(-50%); font-size: 5.5pt }
";

/// One map of the sheet: its file beside the HTML, its frame for the labels, and its credit.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct MapFile {
    pub(crate) file: String,
    pub(crate) frame: MapFrame,
    pub(crate) credit: String,
}

/// One list row: the POIs of one category close together, with their number.
#[derive(Debug, Clone)]
struct Row<'a> {
    number: usize,
    pois: Vec<&'a Poi>,
}

impl Row<'_> {
    /// The km of the row: the km of its first POI.
    fn at_m(&self) -> u32 {
        self.pois.first().map_or(0, |poi| poi.at_m)
    }

    fn group(&self) -> Option<PoiGroup> {
        self.pois.first().map(|poi| poi.category.group())
    }
}

/// What the pages show, read once: the adventure, its rows, its water gaps and its transport.
pub(crate) struct Content<'a> {
    pub(crate) adventure: &'a Adventure,
    rows: Vec<Row<'a>>,
    /// The stretches without water, and whether the stretch runs to the first water.
    gaps: Vec<(u32, u32, bool)>,
    trips: (Option<&'a Trip>, Option<&'a Trip>),
}

impl<'a> Content<'a> {
    /// Reads the rows of the printed groups with their numbers along the track, and the water
    /// gaps. The POIs come from the track on top, as in the Routes tab.
    pub(crate) fn of(
        adventure: &'a Adventure,
        trips: (Option<&'a Trip>, Option<&'a Trip>),
    ) -> Self {
        let track = data_track(adventure);
        let all: Vec<&Poi> = track.map_or_else(Vec::new, |track| track.pois.iter().collect());
        let numbers = facts::numbers(&all);
        let printed: Vec<&Poi> = all
            .iter()
            .copied()
            .filter(|poi| PRINTED.contains(&poi.category.group()))
            .collect();
        let rows = facts::rows(&printed)
            .into_iter()
            .map(|pois| Row {
                number: pois
                    .first()
                    .and_then(|poi| numbers.get(poi.osm_id.as_str()))
                    .copied()
                    .unwrap_or_default(),
                pois,
            })
            .collect();
        let length = track.map_or(0, |track| track.stats.distance_m);
        let water: Vec<&Poi> = all
            .iter()
            .copied()
            .filter(|poi| poi.category.group() == PoiGroup::Water)
            .collect();
        // Without POIs, the whole track would read as one gap.
        let gaps = if all.is_empty() {
            Vec::new()
        } else {
            facts::water_gaps(&water, length)
                .into_iter()
                .enumerate()
                .map(|(index, (from, to))| (from, to, index == 0 && to < length))
                .collect()
        };
        Self {
            adventure,
            rows,
            gaps,
            trips,
        }
    }

    /// The height of the map on the first page in millimetres: the page without the head, the
    /// transport, the notes, the credit and the profile.
    pub(crate) fn first_map_mm(&self) -> f64 {
        let (there, back) = self.trips;
        let transport = [there, back]
            .into_iter()
            .flatten()
            .map(|trip| trip.itinerary.legs.len() + 2)
            .max()
            .unwrap_or_default();
        let notes = self.adventure.notes.trim();
        let notes = if notes.is_empty() {
            0
        } else {
            2 + notes
                .lines()
                .map(|line| line.chars().count().div_ceil(NOTE_COLUMN).max(1))
                .sum::<usize>()
        };
        let top = HEAD_MM + (transport + notes) as f64 * LINE_MM;
        (Self::map_mm() - top).max(FIRST_MAP_MIN_MM)
    }

    /// The height of the map on a page after the first in millimetres.
    pub(crate) fn map_mm() -> f64 {
        PAGE_MM - PROFILE_MM - CREDIT_MM - 2.0
    }

    /// The dots of the map: the POIs of the printed groups.
    pub(crate) fn pins(&self) -> Vec<Pin> {
        self.rows
            .iter()
            .flat_map(|row| &row.pois)
            .map(|poi| Pin {
                at: poi.at,
                focused: false,
                group: poi.category.group(),
            })
            .collect()
    }
}

/// What the sheet shows. The caller reads it from the store and from the files of the track.
pub(crate) struct Sheet<'a> {
    pub(crate) content: &'a Content<'a>,
    /// The distance and the elevation of each point of the track of the sheet.
    pub(crate) series: &'a [(f64, f64)],
    /// The sections of the map pages.
    pub(crate) sections: &'a [Section],
    /// The map of each section, `None` where no tile came.
    pub(crate) maps: &'a [Option<MapFile>],
    pub(crate) zone: &'a TimeZone,
}

/// The HTML of the pages of the sheet: the map pages, then the list pages.
pub(crate) fn html(sheet: &Sheet<'_>) -> String {
    let count = sheet.sections.len();
    let maps = sheet.sections.iter().enumerate().map(|(index, &section)| {
        format!(
            "<section class=\"page\">{}</section>\n",
            map_page(sheet, index, section, index + 1 == count)
        )
    });
    let lists = list_pages(sheet.content).into_iter().map(|columns| {
        format!("<section class=\"page\"><div class=\"columns\">{columns}</div></section>\n")
    });
    format!(
        "<!doctype html>\n<html lang=\"en\"><head><meta charset=\"utf-8\"><title>{}</title>\
         <style>{STYLE}</style></head><body>\n{}</body></html>\n",
        escape(&sheet.content.adventure.name),
        maps.chain(lists).collect::<String>()
    )
}

/// One map page: on the first page the head, the transport and the notes, then the map of
/// `section`, its credit and its profile.
fn map_page(sheet: &Sheet<'_>, index: usize, section: Section, last: bool) -> String {
    let mut parts = Vec::new();
    let height = if index == 0 {
        parts.push(head(sheet.content.adventure));
        parts.push(top(sheet.content, sheet.zone));
        sheet.content.first_map_mm()
    } else {
        Content::map_mm()
    };
    let caption = format!(
        "{} km {}–{}",
        page_number(index, sheet.sections.len()),
        tracks::km_number(tuilibr::cells::round_to_u32(section.from_m)),
        tracks::km_number(tuilibr::cells::round_to_u32(section.to_m))
    );
    let map = sheet.maps.get(index).and_then(Option::as_ref);
    parts.push(map_html(sheet.content, map, (section, last), height));
    let credit = map.map_or("", |map| map.credit.as_str());
    parts.push(format!(
        "<div class=\"credit\">{} · {}</div>",
        escape(&caption),
        escape(credit)
    ));
    parts.push(profile::svg(sheet.series, sheet.content, section, last));
    parts.concat()
}

/// `1/4 ·` on a sheet of several pages, else nothing.
fn page_number(index: usize, count: usize) -> String {
    if count > 1 {
        format!("{}/{count} ·", index + 1)
    } else {
        String::new()
    }
}

/// The head: the name, then the dates, the region, the facets and the totals.
fn head(adventure: &Adventure) -> String {
    let mut meta = vec![format::adventure_dates(adventure)];
    meta.extend(adventure.region.clone());
    meta.push(format::facets(adventure));
    if let Some(track) = adventure.plan_track() {
        meta.push(tracks::summary(&track.stats));
    }
    format!(
        "<div class=\"head\"><b>{}</b><br>{}</div>",
        escape(&adventure.name),
        escape(&meta.join(" · "))
    )
}

/// The way there and the way back side by side, then the notes across the page.
fn top(content: &Content<'_>, zone: &TimeZone) -> String {
    let (there, back) = content.trips;
    let ways: Vec<String> = [("There", there), ("Back", back)]
        .into_iter()
        .filter_map(|(title, trip)| Some(format!("<div>{}</div>", trip_block(title, trip?, zone))))
        .collect();
    let mut parts = Vec::new();
    if !ways.is_empty() {
        parts.push(format!("<div class=\"top\">{}</div>", ways.concat()));
    }
    let notes = content.adventure.notes.trim();
    if !notes.is_empty() {
        parts.push(format!(
            "<h3>Notes</h3><div class=\"notes\">{}</div>",
            escape(notes)
        ));
    }
    parts.concat()
}

/// The map of a section with the numbers of its rows, or an empty frame without tiles.
fn map_html(
    content: &Content<'_>,
    map: Option<&MapFile>,
    (section, last): (Section, bool),
    height_mm: f64,
) -> String {
    let style = format!("height:{height_mm:.1}mm");
    let Some(map) = map else {
        return format!("<div class=\"map\" style=\"{style}\"></div>");
    };
    let (width, height) = (f64::from(map.frame.width), f64::from(map.frame.height));
    let mut placed: Vec<(f64, f64)> = Vec::new();
    let mut labels = Vec::new();
    // The rows of the section first, so they win a crowded place.
    let ordered = content
        .rows
        .iter()
        .filter(|row| section.holds(f64::from(row.at_m()), last))
        .chain(
            content
                .rows
                .iter()
                .filter(|row| !section.holds(f64::from(row.at_m()), last)),
        );
    for row in ordered {
        let Some(first) = row.pois.first() else {
            continue;
        };
        let (x, y) = map.frame.pixel(first.at);
        let (left, top) = (x / width, y / height);
        let free = placed.iter().all(|&(other_left, other_top)| {
            (left - other_left).abs() > LABEL_GAP.0 || (top - other_top).abs() > LABEL_GAP.1
        });
        if !(0.0..0.97).contains(&left) || !(0.02..0.98).contains(&top) || !free {
            continue;
        }
        placed.push((left, top));
        labels.push(format!(
            "<span class=\"label\" style=\"left:{:.2}%;top:{:.2}%\">{}</span>",
            left * 100.0,
            top * 100.0,
            row.number
        ));
    }
    format!(
        "<div class=\"map\" style=\"{style}\"><img src=\"{}\" alt=\"Map\">{}</div>",
        escape(&map.file),
        labels.concat()
    )
}

/// The list pages: every row of the track in its list, filled into the columns of the pages. A
/// heading keeps at least one row under it, and a list that goes on on a new page repeats its
/// heading.
fn list_pages(content: &Content<'_>) -> Vec<String> {
    let rows_of = |group: PoiGroup| -> Vec<String> {
        content
            .rows
            .iter()
            .filter(|row| row.group() == Some(group))
            .map(poi_row)
            .collect()
    };
    let gaps: Vec<String> = content
        .gaps
        .iter()
        .map(|&(from, to, first)| gap_row(from, to, first))
        .collect();
    let lists = [
        ("Water", rows_of(PoiGroup::Water)),
        ("Water gaps", gaps),
        ("Food and resupply", rows_of(PoiGroup::Food)),
        ("Stay and go", rows_of(PoiGroup::StayAndGo)),
    ];
    let mut columns: Vec<Vec<String>> = vec![Vec::new()];
    let mut used = 0;
    for (title, rows) in lists.iter().filter(|(_, rows)| !rows.is_empty()) {
        for (index, row) in rows.iter().enumerate() {
            // A heading takes two lines and keeps one row under it.
            let need = if index == 0 { 3 } else { 1 };
            if used + need > COLUMN_LINES {
                columns.push(Vec::new());
                used = 0;
            }
            let new_page = used == 0 && columns.len() > 1 && columns.len() % COLUMNS == 1;
            let Some(column) = columns.last_mut() else {
                continue;
            };
            if index == 0 {
                column.push(format!("<h3>{}</h3>", escape(title)));
                used += 2;
            } else if new_page {
                column.push(format!("<h3>{} (cont.)</h3>", escape(title)));
                used += 2;
            }
            column.push(row.clone());
            used += 1;
        }
    }
    columns
        .chunks(COLUMNS)
        .filter(|page| page.iter().any(|column| !column.is_empty()))
        .map(|page| {
            page.iter().fold(String::new(), |mut html, column| {
                html.push_str("<div class=\"column\">");
                html.push_str(&column.concat());
                html.push_str("</div>");
                html
            })
        })
        .collect()
}

/// One row of one line: the number, the km, the kind with its count, the names, and the
/// distance from the track when it is more than `FAR_M`.
fn poi_row(row: &Row<'_>) -> String {
    let Some(first) = row.pois.first() else {
        return String::new();
    };
    let names: Vec<&str> = row
        .pois
        .iter()
        .filter_map(|poi| poi.name.as_deref())
        .collect();
    let kind = if row.pois.len() > 1 {
        format!("{}× {}", row.pois.len(), first.category.short())
    } else {
        first.category.short().to_owned()
    };
    let off = row
        .pois
        .iter()
        .map(|poi| poi.off_m)
        .min()
        .unwrap_or_default();
    let far = if off > FAR_M {
        format!("<span class=\"dim far\">{}</span>", escape(&distance(off)))
    } else {
        String::new()
    };
    format!(
        "<div class=\"r\"><span class=\"n\">{}</span><span class=\"k\">{}</span>\
         <span class=\"t\"><span class=\"dim\">{}</span> {}</span>{far}</div>",
        row.number,
        tracks::km_number(first.at_m),
        escape(&kind),
        escape(&names.join(", "))
    )
}

/// A distance in metres below 1 km, else in km with one decimal.
fn distance(metres: u32) -> String {
    if metres < 1000 {
        format!("{metres} m")
    } else {
        tracks::kilometres(metres)
    }
}

/// One water gap of one line.
fn gap_row(from: u32, to: u32, first: bool) -> String {
    let what = if first {
        "to the first water"
    } else {
        "without water"
    };
    format!(
        "<div class=\"r\"><span class=\"k\">{}–{}</span><span class=\"t\">{} {what}</span></div>",
        tracks::km_number(from),
        tracks::km_number(to),
        tracks::kilometres(to - from)
    )
}

/// The legs of the way `title`, one line each, under a heading with the date and the places.
fn trip_block(title: &str, trip: &Trip, zone: &TimeZone) -> String {
    let date = trip
        .itinerary
        .departure
        .to_zoned_datetime(zone.clone())
        .strftime("%a %-d %b")
        .to_string();
    let rows: Vec<String> = trip
        .itinerary
        .legs
        .iter()
        .map(|leg| {
            let line = leg.line.clone().unwrap_or_else(|| leg.mode.to_lowercase());
            format!(
                "<div class=\"r\"><span class=\"k\">{}</span><span class=\"t\">{} → {} \
                 <span class=\"dim\">{}</span></span><span>{}</span></div>",
                clock(leg.departure, zone),
                escape(&leg.from.name),
                escape(&leg.to.name),
                escape(&line),
                clock(leg.arrival, zone)
            )
        })
        .collect();
    format!(
        "<h3>{title} · {date} · {} → {}</h3>{}",
        escape(&trip.origin),
        escape(&trip.destination),
        rows.concat()
    )
}

/// The track with the POIs and the areas: the fetch stores them on the track on top, the
/// tracked track when the adventure has both.
fn data_track(adventure: &Adventure) -> Option<&Track> {
    adventure.track(adventure.top_track()?)
}

/// The local clock time of `instant`.
fn clock(instant: Timestamp, zone: &TimeZone) -> String {
    tuilibr::time::clock(&instant.to_zoned_datetime(zone.clone()), false)
}

/// `text` safe in HTML text and in a quoted attribute.
pub(super) fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#39;"),
            other => escaped.push(other),
        }
    }
    escaped
}

#[cfg(test)]
mod tests;
