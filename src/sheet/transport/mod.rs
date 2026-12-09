//! The A4 sheet of the right pane of the Transport tab, pure: the results of the search, or the
//! way there and the way back of a saved transport. A head names the search or the transport.
//! Each connection follows with its departure, its arrival and its transfers, then one line per
//! leg: the departure and the arrival, the line, the stops and the platform. A connection that does
//! not fit the rest of a page starts the next page (`docs/SHEET-PLAN.md`, decision 16).

use anyhow::{Result, bail};
use jiff::tz::TimeZone;

use super::{
    content::{LINE_MM, PAGE_MM},
    layout::{BLACK, Canvas, GREY, MARGIN_MM, Page, ROW_PT},
    sections::MAP_WIDTH_MM,
};
use crate::{
    model::{Itinerary, Transport},
    transit::{Found, Search},
    tui::transport::format,
};

/// The font size of the name in the head.
const NAME_PT: f64 = 14.0;

/// The lines of the head on the first page: the name, the line under it and a free line.
const HEAD_LINES: usize = 4;

/// The characters of the departure and the arrival with their gap, and of a line name.
const TIMES_CHARACTERS: usize = 13;
const LINE_CHARACTERS: usize = 16;

/// What the right pane shows.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Shown<'a> {
    /// The results of the search.
    Results {
        search: &'a Search,
        found: &'a [Found],
    },
    /// The selected transport with the name of its adventure.
    Transport {
        transport: &'a Transport,
        adventure: Option<&'a str>,
    },
}

impl Shown<'_> {
    /// The name of the head and of the file: the places of the search or of the transport.
    pub(crate) fn title(&self) -> String {
        match self {
            Self::Results { search, .. } => format!("{} → {}", search.origin, search.destination),
            Self::Transport { transport, .. } => format::places(transport),
        }
    }
}

/// One connection: its heading, its legs and the names of the places of its trip.
struct Block<'a> {
    heading: String,
    itinerary: &'a Itinerary,
    origin: &'a str,
    destination: &'a str,
}

impl Block<'_> {
    /// The lines of the block: the heading, the legs and a free line.
    const fn lines(&self) -> usize {
        self.itinerary.legs.len() + 2
    }
}

/// The pages of `shown` with the times in `zone`, for a font with `advance`. Nothing in the
/// right pane, or a search without a result, is an error.
pub(crate) fn pages(shown: Option<Shown<'_>>, zone: &TimeZone, advance: f64) -> Result<Vec<Page>> {
    let Some(shown) = shown else {
        bail!("The right pane is empty: search the trips, or select a saved transport.");
    };
    let (subtitle, blocks) = match shown {
        Shown::Results { search, found } => {
            if found.is_empty() {
                bail!("The search found no trip.");
            }
            results(search, found, zone)
        }
        Shown::Transport {
            transport,
            adventure,
        } => ways(transport, adventure, zone),
    };
    let page_lines = tuilibr::cells::trunc_to_usize(PAGE_MM / LINE_MM);
    let mut canvas = Canvas::new(advance);
    let name = canvas.fit(&shown.title(), MAP_WIDTH_MM, NAME_PT);
    canvas.text((MARGIN_MM, MARGIN_MM + 5.0), (NAME_PT, true, BLACK), &name);
    let subtitle = canvas.fit(&subtitle, MAP_WIDTH_MM, ROW_PT);
    canvas.text(
        (MARGIN_MM, MARGIN_MM + 10.0),
        (ROW_PT, false, GREY),
        &subtitle,
    );
    let mut pages = Vec::new();
    let mut line = HEAD_LINES;
    for block in &blocks {
        // A block longer than a page starts on a fresh page and goes on over its end.
        if line > 0 && line + block.lines() - 1 > page_lines {
            pages.push(std::mem::replace(&mut canvas, Canvas::new(advance)).page());
            line = 0;
        }
        line = draw_block(&mut canvas, block, line, zone);
    }
    pages.push(canvas.page());
    Ok(pages)
}

/// The line under the head and one block per result: `1 · Mon 18 May 06:12 → 08:42 · …`.
fn results<'a>(
    search: &'a Search,
    found: &'a [Found],
    zone: &TimeZone,
) -> (String, Vec<Block<'a>>) {
    let day = format::day(search.query.time, zone);
    let count = match found.len() {
        1 => "1 result".to_owned(),
        count => format!("{count} results"),
    };
    let blocks = found
        .iter()
        .enumerate()
        .map(|(index, found)| Block {
            heading: format::edge(&found.itinerary, &search.query).map_or_else(
                || {
                    format!(
                        "{} · {}",
                        index + 1,
                        format::summary(&found.itinerary, zone)
                    )
                },
                |edge| {
                    let summary = format::summary(&found.itinerary, zone);
                    format!("{} · {edge} · {summary}", index + 1)
                },
            ),
            itinerary: &found.itinerary,
            origin: &search.origin,
            destination: &search.destination,
        })
        .collect();
    (format!("search of {day} · {count}"), blocks)
}

/// The line under the head with the adventure, and one block per way of `transport`.
fn ways<'a>(
    transport: &'a Transport,
    adventure: Option<&str>,
    zone: &TimeZone,
) -> (String, Vec<Block<'a>>) {
    let subtitle = adventure.map_or_else(
        || "saved transport".to_owned(),
        |name| format!("saved transport of {name}"),
    );
    let blocks = [
        ("There", Some(&transport.there)),
        ("Back", transport.back.as_ref()),
    ]
    .into_iter()
    .filter_map(|(word, trip)| Some((word, trip?)))
    .flat_map(|(word, trip)| {
        // The connection before and after the way, in the order of the time (the maintainer,
        // 2026-12-09).
        let neighbours = &trip.neighbours;
        [
            (" · earlier", neighbours.earlier.as_ref()),
            ("", Some(&trip.itinerary)),
            (" · later", neighbours.later.as_ref()),
        ]
        .into_iter()
        .filter_map(move |(edge, itinerary)| {
            let itinerary = itinerary?;
            Some(Block {
                heading: format!(
                    "{word}{edge} · {} · {}",
                    format::way_places(trip),
                    format::summary(itinerary, zone)
                ),
                itinerary,
                origin: &trip.origin,
                destination: &trip.destination,
            })
        })
    })
    .collect();
    (subtitle, blocks)
}

/// Draws `block` from the line `line` on, and gives the line after its free line.
fn draw_block(canvas: &mut Canvas, block: &Block<'_>, line: usize, zone: &TimeZone) -> usize {
    let baseline = |line: usize| MARGIN_MM + (line as f64 + 0.8) * LINE_MM;
    let heading = canvas.fit(&block.heading, MAP_WIDTH_MM, ROW_PT);
    canvas.text((MARGIN_MM, baseline(line)), (ROW_PT, true, BLACK), &heading);
    let right = MARGIN_MM + MAP_WIDTH_MM;
    let line_left = MARGIN_MM + canvas.width(TIMES_CHARACTERS, ROW_PT);
    let stops_left = line_left + canvas.width(LINE_CHARACTERS, ROW_PT);
    let row = (ROW_PT, false, BLACK);
    let secondary = (ROW_PT, false, GREY);
    let mut line = line;
    for leg in &block.itinerary.legs {
        line += 1;
        let y = baseline(line);
        let columns = format::leg_row(leg, block.origin, block.destination, zone);
        let times = format!("{}–{}", columns.time, format::clock(leg.arrival, zone));
        canvas.text((MARGIN_MM, y), row, &times);
        let name = canvas.fit(&columns.line, stops_left - line_left - 1.0, ROW_PT);
        canvas.text((line_left, y), secondary, &name);
        let platform = canvas.width(columns.platform.chars().count() + 2, ROW_PT);
        let stops = canvas.fit(&columns.stops, right - stops_left - platform, ROW_PT);
        canvas.text((stops_left, y), row, &stops);
        let after = stops_left + canvas.width(stops.chars().count() + 2, ROW_PT);
        canvas.text((after, y), secondary, &columns.platform);
    }
    line + 2
}

#[cfg(test)]
mod tests;
