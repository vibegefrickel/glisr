//! The A4 sheet of an adventure as one HTML file, pure. The front holds the name, the dates, the
//! stats, the sun, the overview map, the elevation profile and the notes. The back holds the
//! transport there and back, the water gaps, the water, the food, the places to stay and go,
//! the protected areas and the sights. Each page has the fixed size of A4 and hides what does
//! not fit, and each list stops at a cap with `… N more`, so the sheet never takes a third page.

use jiff::{Timestamp, tz::TimeZone};

use crate::{
    chart::profile,
    model::{Adventure, AreaSection, Poi, PoiGroup, Track, TrackKind, Trip},
    pois::facts,
    sky::sun_times,
    tracks,
    tui::routes::format,
};

/// The most rows of a list on the back.
const WATER_ROWS: usize = 30;
const FOOD_ROWS: usize = 24;
const STAY_ROWS: usize = 16;
const SIGHT_ROWS: usize = 12;
const AREA_ROWS: usize = 12;

/// The points of the profile line.
const PROFILE_POINTS: usize = 400;

/// The style of the two pages: A4 without a margin of the printer, 10 mm inside each page.
const STYLE: &str = "@page { size: A4; margin: 0 }
* { box-sizing: border-box }
body { margin: 0; font: 7.5pt/1.3 'Berkeley Mono', 'SF Mono', Menlo, monospace; color: #000 }
.page { width: 210mm; height: 297mm; padding: 10mm; overflow: hidden; break-after: page }
.page:last-child { break-after: auto }
h1 { font-size: 14pt; margin: 0 0 1mm }
h2 { font-size: 9.5pt; margin: 3mm 0 1mm; border-bottom: 0.3mm solid #000 }
p { margin: 0 0 1mm }
.map { display: block; width: 190mm; height: 140mm; object-fit: contain; border: 0.3mm solid #000; margin-top: 2mm }
.credit { font-size: 6pt; color: #555 }
.profile { display: block; width: 190mm; height: 32mm }
.axis { display: flex; justify-content: space-between; font-size: 7pt; color: #333 }
.columns { column-count: 2; column-gap: 6mm }
.block { break-inside: avoid }
table { width: 100%; border-collapse: collapse }
td { padding: 0.2mm 1.5mm 0.2mm 0; vertical-align: top }
td.km { text-align: right; white-space: nowrap }
.dim { color: #555 }
.notes { white-space: pre-wrap }
";

/// What the sheet shows. The caller reads it from the store and from the files of the track.
pub(crate) struct Sheet<'a> {
    pub(crate) adventure: &'a Adventure,
    /// The distance and the elevation of each point of the track of the sheet.
    pub(crate) series: &'a [(f64, f64)],
    /// The way there and the way back of the transport of the adventure.
    pub(crate) trips: (Option<&'a Trip>, Option<&'a Trip>),
    /// The file name of the map picture beside the sheet and the credit of its layer.
    pub(crate) map: Option<(&'a str, &'a str)>,
    pub(crate) zone: &'a TimeZone,
}

/// The HTML of the two pages of the sheet.
pub(crate) fn html(sheet: &Sheet<'_>) -> String {
    let adventure = sheet.adventure;
    format!(
        "<!doctype html>\n<html lang=\"en\"><head><meta charset=\"utf-8\"><title>{}</title>\
         <style>{STYLE}</style></head><body>\n<section class=\"page\">{}</section>\n\
         <section class=\"page\">{}</section>\n</body></html>\n",
        escape(&adventure.name),
        front(sheet),
        back(sheet)
    )
}

/// The front: the head, the map, the profile and the notes.
fn front(sheet: &Sheet<'_>) -> String {
    let adventure = sheet.adventure;
    let mut meta = vec![format::adventure_dates(adventure)];
    meta.extend(adventure.region.clone());
    meta.push(format::facets(adventure));
    let mut parts = vec![
        format!("<h1>{}</h1>", escape(&adventure.name)),
        format!("<p>{}</p>", escape(&meta.join(" · "))),
    ];
    if let Some(track) = sheet_track(adventure) {
        let summary = escape(&tracks::summary(&track.stats));
        parts.push(format!("<p><b>{summary}</b></p>"));
    }
    if let Some(sun) = sun_line(adventure, sheet.zone) {
        parts.push(format!("<p>{}</p>", escape(&sun)));
    }
    if let Some((file, credit)) = sheet.map {
        parts.push(format!(
            "<img class=\"map\" src=\"{}\" alt=\"Map\"><div class=\"credit\">{}</div>",
            escape(file),
            escape(credit)
        ));
    }
    parts.push(profile_svg(sheet));
    if !adventure.notes.trim().is_empty() {
        let notes = escape(adventure.notes.trim());
        parts.push(format!("<h2>Notes</h2><div class=\"notes\">{notes}</div>"));
    }
    parts.concat()
}

/// The back: the transport, the water gaps and the lists of the POIs and the areas.
fn back(sheet: &Sheet<'_>) -> String {
    let adventure = sheet.adventure;
    let (there, back) = sheet.trips;
    let mut parts = vec!["<div class=\"columns\">".to_owned()];
    for (title, trip) in [("There", there), ("Back", back)] {
        if let Some(trip) = trip {
            parts.push(trip_block(title, trip, sheet.zone));
        }
    }
    let track = data_track(adventure);
    let pois: Vec<&Poi> = track.map_or_else(Vec::new, |track| track.pois.iter().collect());
    let length = track.map_or(0, |track| track.stats.distance_m);
    let water: Vec<&Poi> = of_group(&pois, PoiGroup::Water);
    let gaps = facts::water_gaps(&water, length);
    // Without POIs, the whole track would read as one gap.
    if !gaps.is_empty() && !pois.is_empty() {
        let rows: Vec<String> = gaps
            .iter()
            .map(|&(from, to)| {
                row(&[
                    (
                        format!("{}–{}", tracks::km_number(from), tracks::km_number(to)),
                        "km",
                    ),
                    (
                        format!("{} without water", tracks::kilometres(to - from)),
                        "",
                    ),
                ])
            })
            .collect();
        parts.push(block("Water gaps", &rows, 0));
    }
    for (title, group, cap) in [
        ("Water", PoiGroup::Water, WATER_ROWS),
        ("Food and resupply", PoiGroup::Food, FOOD_ROWS),
        ("Stay and go", PoiGroup::StayAndGo, STAY_ROWS),
    ] {
        let rows: Vec<String> = of_group(&pois, group).into_iter().map(poi_row).collect();
        parts.push(block(title, &rows, cap));
    }
    let areas: Vec<String> = track
        .map_or(&[][..], |track| track.areas.as_slice())
        .iter()
        .map(area_row)
        .collect();
    parts.push(block("Protected areas", &areas, AREA_ROWS));
    let sights: Vec<String> = of_group(&pois, PoiGroup::Sights)
        .into_iter()
        .map(poi_row)
        .collect();
    parts.push(block("Sights", &sights, SIGHT_ROWS));
    parts.push("</div>".to_owned());
    parts.concat()
}

/// The track of the sheet: the planned track, else the tracked track.
fn sheet_track(adventure: &Adventure) -> Option<&Track> {
    adventure
        .track(TrackKind::Planned)
        .or_else(|| adventure.track(TrackKind::Tracked))
}

/// The track with the POIs and the areas: the fetch stores them on the track on top, the
/// tracked track when the adventure has both.
fn data_track(adventure: &Adventure) -> Option<&Track> {
    adventure.track(adventure.top_track()?)
}

/// The POIs of `group`, in the order of the track.
fn of_group<'a>(pois: &[&'a Poi], group: PoiGroup) -> Vec<&'a Poi> {
    pois.iter()
        .copied()
        .filter(|poi| poi.category.group() == group)
        .collect()
}

/// A list with its heading, at most `cap` rows and `… N more` after them. A cap of 0 shows every
/// row. An empty list shows nothing.
fn block(title: &str, rows: &[String], cap: usize) -> String {
    if rows.is_empty() {
        return String::new();
    }
    let shown = if cap == 0 {
        rows.len()
    } else {
        cap.min(rows.len())
    };
    let more = if shown < rows.len() {
        format!("<p class=\"dim\">… {} more</p>", rows.len() - shown)
    } else {
        String::new()
    };
    format!(
        "<div class=\"block\"><h2>{title}</h2><table>{}</table>{more}</div>",
        rows[..shown].concat()
    )
}

/// One table row of cells with their classes.
fn row(cells: &[(String, &str)]) -> String {
    let cells: Vec<String> = cells
        .iter()
        .map(|(text, class)| {
            if class.is_empty() {
                format!("<td>{}</td>", escape(text))
            } else {
                format!("<td class=\"{class}\">{}</td>", escape(text))
            }
        })
        .collect();
    format!("<tr>{}</tr>", cells.concat())
}

/// A POI: the km, the category, the name, the distance from the track and the opening hours.
fn poi_row(poi: &Poi) -> String {
    let hours = poi.opening_hours.as_deref().unwrap_or_default();
    row(&[
        (tracks::km_number(poi.at_m), "km"),
        (poi.category.short().to_owned(), "dim"),
        (poi.name.clone().unwrap_or_default(), ""),
        (format!("{} m", poi.off_m), "km"),
        (hours.to_owned(), "dim"),
    ])
}

/// A protected area: the km, the class and the name.
fn area_row(area: &AreaSection) -> String {
    row(&[
        (
            format!(
                "{}–{}",
                tracks::km_number(area.from_m),
                tracks::km_number(area.to_m)
            ),
            "km",
        ),
        (area.class.short().to_owned(), "dim"),
        (area.name.clone(), ""),
    ])
}

/// The legs of the way `title`: the departure date, then each ride with its times.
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
            row(&[
                (clock(leg.departure, zone), "km"),
                (format!("{} → {}", leg.from.name, leg.to.name), ""),
                (clock(leg.arrival, zone), "km"),
                (line, "dim"),
            ])
        })
        .collect();
    let heading = format!(
        "{title} · {date} · {} → {}",
        escape(&trip.origin),
        escape(&trip.destination)
    );
    block(&heading, &rows, 0)
}

/// The profile of the track as one line, with the water points as blue ticks, the range of the
/// elevation and the km under it. Nothing without elevations.
fn profile_svg(sheet: &Sheet<'_>) -> String {
    let Some(values) = profile::sample(sheet.series, PROFILE_POINTS) else {
        return String::new();
    };
    // The range comes from every point, because the samples can miss a peak.
    let (low, high) = sheet
        .series
        .iter()
        .fold((f64::MAX, f64::MIN), |(low, high), &(_, value)| {
            (low.min(value), high.max(value))
        });
    let span = (high - low).max(1.0);
    let step = 1000.0 / (values.len() - 1).max(1) as f64;
    let points: Vec<String> = values
        .iter()
        .enumerate()
        .map(|(index, value)| {
            format!(
                "{:.1},{:.1}",
                index as f64 * step,
                195.0 - (value - low) / span * 185.0
            )
        })
        .collect();
    let (first, last) = profile::extent(&[sheet.series]).unwrap_or((0.0, 1.0));
    let length = (last - first).max(1.0);
    let pois: Vec<&Poi> =
        // The ticks need the km of the profile, so only the POIs of its own track.
        sheet_track(sheet.adventure)
            .filter(|track| data_track(sheet.adventure).is_some_and(|data| data.kind == track.kind))
            .map_or_else(Vec::new, |track| track.pois.iter().collect());
    let ticks: Vec<String> = of_group(&pois, PoiGroup::Water)
        .iter()
        .map(|poi| {
            let x = (f64::from(poi.at_m) - first) / length * 1000.0;
            format!(
                "<line x1=\"{x:.1}\" y1=\"0\" x2=\"{x:.1}\" y2=\"200\" stroke=\"#0a6bb3\" \
                 stroke-width=\"1\" vector-effect=\"non-scaling-stroke\"/>"
            )
        })
        .collect();
    format!(
        "<h2>Elevation profile</h2><svg class=\"profile\" viewBox=\"0 0 1000 200\" \
         preserveAspectRatio=\"none\">{}<polyline fill=\"none\" stroke=\"#000\" \
         stroke-width=\"1.5\" vector-effect=\"non-scaling-stroke\" points=\"{}\"/></svg>\
         <div class=\"axis\"><span>0 km · {low:.0}–{high:.0} m</span>\
         <span class=\"dim\">blue: water</span><span>{} km</span></div>",
        ticks.concat(),
        points.join(" "),
        tracks::km_number(tuilibr::cells::round_to_u32(last))
    )
}

/// The sunrise and the sunset of the first day at the start of the track.
fn sun_line(adventure: &Adventure, zone: &TimeZone) -> Option<String> {
    let date = adventure.start_date?;
    let start = sheet_track(adventure)?.stats.start;
    let sun = sun_times(date, start.latitude, start.longitude);
    let time = |seconds: i64| {
        Timestamp::from_second(seconds + 30)
            .map_or_else(|_| "--:--".to_owned(), |instant| clock(instant, zone))
    };
    Some(format!(
        "Sunrise {} · sunset {} on the first day",
        sun.sunrise.map_or_else(|| "none".to_owned(), time),
        sun.sunset.map_or_else(|| "none".to_owned(), time)
    ))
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
