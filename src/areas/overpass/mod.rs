//! The national parks and the nature reserves of OSM from the Overpass API:
//! `boundary=national_park`, `boundary=protected_area` with `protect_class=2` and
//! `leisure=nature_reserve` along the parts of the track abroad.
//!
//! Each tag statement carries its own `around` with the simplified line of one part, as the
//! query of the POIs does (`areas::corridor`), so a long track does not ask for the areas of its
//! whole box. The radius covers the distance of the track from the simplified line. A track that
//! enters an area crosses its border near the line, so `around` finds the way or a member way of
//! the relation. A part that starts inside an area does not cross its border: `is_in` with the
//! first point of each part and `pivot` give the ways and the relations of the areas that hold
//! the point. The sections follow from the full track, so an area near the line that the track
//! does not enter gives no section.
//!
//! The usage policy of `overpass-api.de` asks for fewer than 10 000 requests and less than 1 GB
//! a day, and gives each client a few slots. An answer with the status 429 means that no slot is
//! free, and 502 or 504 means that the server is at capacity. A long track splits into at most
//! `MOST_QUERIES` queries (`corridor::split`), and `ask` lets one request of the areas or of the
//! POIs run at a time, with a User-Agent that names glisr. When an instance gives no answer, 429
//! or a 5xx status, `ask` asks the next instance of `INTERPRETERS`. After a round with 429, 502
//! or 504, `ask` waits and asks again.

use std::{collections::HashMap, time::Duration};

use anyhow::{Context, Result};
use geo::{Intersects, LineString, MultiPolygon, Point, Polygon};
use serde::{Deserialize, de::DeserializeOwned};
use tokio::sync::Semaphore;

use super::{corridor, sections::Area};
use crate::{
    http,
    model::{AreaClass, AreaSource, Coordinate},
    pois::query::QUERY_LIMIT,
};

/// The interpreters of the public Overpass instances, the main instance first. When one gives
/// no answer or any status but 400, `ask` goes on with the next.
pub(crate) const INTERPRETERS: [&str; 3] = [
    "https://overpass-api.de/api/interpreter",
    "https://overpass.private.coffee/api/interpreter",
    "https://overpass.kumi.systems/api/interpreter",
];

/// The wait for one answer. Overpass stops a query after the 60 s of `[timeout:60]`, and a busy
/// server sent that remark after 94 s, so the wait is longer. The areas and the POIs share it.
pub(crate) const TIMEOUT: Duration = Duration::from_secs(120);

/// The waits after a busy answer before the next try. After the last wait, the status is the
/// error, and `r` asks again.
const BACKOFF: [Duration; 2] = [Duration::from_secs(15), Duration::from_secs(45)];

/// The one request to Overpass that runs now. The fetches of the areas and of the POIs share it.
static SLOT: Semaphore = Semaphore::const_new(1);

/// The Overpass interpreters in the order of the asks, and the waits after a busy answer. A
/// test points it at the test server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Interpreter {
    pub(crate) urls: Vec<String>,
    pub(crate) waits: Vec<Duration>,
}

impl Default for Interpreter {
    fn default() -> Self {
        Self {
            urls: INTERPRETERS.map(str::to_owned).to_vec(),
            waits: BACKOFF.to_vec(),
        }
    }
}

impl Interpreter {
    /// The interpreter below the base URL of the test server, without a wait.
    #[cfg(test)]
    pub(crate) fn below(base: &str) -> Self {
        Self {
            urls: vec![format!("{base}/overpass")],
            waits: Vec::new(),
        }
    }
}

/// The answer of `query`. The request waits for the slot, so one request runs at a time. The
/// query goes as the form field `data` of a POST request, which Overpass accepts, so a long
/// line of a track does not meet the limit of a request line. Each round asks the interpreters
/// in order until one answers. After a round with a busy answer, the next wait comes and the
/// next round starts. The error of the last interpreter is the error of the ask.
pub(crate) async fn ask<T: DeserializeOwned>(
    client: &reqwest::Client,
    interpreter: &Interpreter,
    query: &str,
) -> Result<T> {
    let _slot = SLOT
        .acquire()
        .await
        .context("wait for the slot of Overpass")?;
    let mut waits = interpreter.waits.iter();
    loop {
        let mut busy = false;
        let mut last = None;
        for url in &interpreter.urls {
            let parsed =
                reqwest::Url::parse(url).with_context(|| format!("build the URL {url}"))?;
            match http::post_form_with_backoff(client, parsed, &[("data", query)], &[]).await {
                Ok(answer) => return Ok(answer),
                // Overpass answers 400 to a bad query, and every interpreter would refuse it.
                // Another status, as a 403 of the access rules of a mirror, is no fault of the
                // query.
                Err(error) if http::refused(&error) => return Err(error),
                Err(error) => {
                    tracing::info!(error = %error, "Overpass fails, ask the next interpreter");
                    busy |= http::busy(&error);
                    last = Some(error);
                }
            }
        }
        let error = last.context("no Overpass interpreter")?;
        let Some(wait) = waits.next().filter(|_| busy) else {
            return Err(error);
        };
        tokio::time::sleep(*wait).await;
    }
}

/// The attribution of the OSM areas and the POIs in the data sources of the help.
pub(crate) const ATTRIBUTION: &str = "© OpenStreetMap contributors";

/// The tag filters of the national parks and the nature reserves. Each filter repeats the line
/// of each part, so the first filter takes both tags with one regular expression on the key and
/// one on the value. No area has `boundary=nature_reserve` or `leisure=national_park`.
const FILTERS: [&str; 2] = [
    "[~\"^(boundary|leisure)$\"~\"^(national_park|nature_reserve)$\"]",
    "[\"boundary\"=\"protected_area\"][\"protect_class\"=\"2\"]",
];

/// The tags of `FILTERS`, one pair each. The osmium filter of the offline file asks for them, and
/// `class` drops an area without its class.
pub(crate) const TAGS: [(&str, &str); 3] = [
    ("boundary", "national_park"),
    ("boundary", "protected_area"),
    ("leisure", "nature_reserve"),
];

/// The most `is_in` statements of a query. Each part abroad starts with a point in Germany or
/// at the border, so most parts start outside a large park. Eight statements cost less than
/// 300 bytes, and the simplification cannot shrink them, so a track with many parts still fits
/// `QUERY_LIMIT`.
const HOLDERS: usize = 8;

/// The most queries of one fetch. Each query waits for its answer, and a track of 700 km
/// needs a few.
pub(crate) const MOST_QUERIES: usize = 16;

/// The queries of the areas along `parts`, with the full geometry, each within `QUERY_LIMIT` and
/// with a radius of at most `corridor::WIDEST_DEVIATION_M`. No query without a part. A query that
/// does not fit after the simplification is the error, and so are more than `MOST_QUERIES`.
pub(crate) fn queries(parts: &[Vec<Coordinate>]) -> Result<Vec<String>, String> {
    queries_within(parts, QUERY_LIMIT)
}

/// The queries of `parts` within `limit` bytes.
fn queries_within(parts: &[Vec<Coordinate>], limit: usize) -> Result<Vec<String>, String> {
    let build = |chunk: &[Vec<Coordinate>]| {
        let starts = starts(chunk);
        corridor::fit(chunk, 0, limit, |lines, radius_m| {
            text(lines, radius_m, &starts)
        })
    };
    let widest = corridor::Widest {
        radius_m: corridor::WIDEST_DEVIATION_M,
        area_m2: f64::INFINITY,
    };
    let queries = corridor::split(parts, limit, widest, &build);
    if queries.len() > MOST_QUERIES {
        return Err(format!(
            "The track abroad needs {} Overpass queries, more than {MOST_QUERIES}.",
            queries.len()
        ));
    }
    if let Some(length) = queries
        .iter()
        .map(|query| corridor::encoded_len(&query.text))
        .find(|&length| length > limit)
    {
        return Err(format!(
            "The Overpass query of the {} parts abroad takes {length} bytes, more than {limit}.",
            parts.len()
        ));
    }
    Ok(queries.into_iter().map(|query| query.text).collect())
}

/// The first points of at most `HOLDERS` parts, spread evenly over the parts.
fn starts(parts: &[Vec<Coordinate>]) -> Vec<Coordinate> {
    let firsts: Vec<Coordinate> = parts
        .iter()
        .filter_map(|part| part.first().copied())
        .collect();
    if firsts.len() <= HOLDERS {
        return firsts;
    }
    (0..HOLDERS)
        .filter_map(|index| firsts.get(index * firsts.len() / HOLDERS).copied())
        .collect()
}

/// The text of the query: the areas that hold a point of `starts`, then one statement for the
/// ways and the relations per filter and per line, each with `around` along its line.
fn text(lines: &[Vec<Coordinate>], radius_m: u32, starts: &[Coordinate]) -> String {
    let holders: Vec<String> = starts
        .iter()
        .map(|start| format!("is_in({});", corridor::positions(&[*start], ",", ",")))
        .collect();
    let holders = holders.concat();
    let statements: String = FILTERS
        .iter()
        .flat_map(|filter| {
            let held = format!("wr{filter}(pivot.holders);");
            let along = lines.iter().map(move |line| {
                let around = format!(
                    "(around:{radius_m},{})",
                    corridor::positions(line, ",", ",")
                );
                format!("wr{filter}{around};")
            });
            std::iter::once(held).chain(along)
        })
        .collect();
    format!("[out:json][timeout:60];({holders})->.holders;({statements});out geom;")
}

/// The areas of an answer, and the remark of a query that stopped early.
#[derive(Debug)]
pub(crate) struct Found {
    pub(crate) areas: Vec<Area>,
    /// Overpass answers with the status 200 and a remark after a timeout or without memory. The
    /// areas can then miss some or all, so the fetch stores none of them.
    pub(crate) remark: Option<String>,
}

/// The areas of `query`.
pub(crate) async fn areas(
    client: &reqwest::Client,
    interpreter: &Interpreter,
    query: &str,
) -> Result<Found> {
    let mut answer: Answer = ask(client, interpreter, query)
        .await
        .context("the protected areas of OSM")?;
    let remark = answer.remark.take();
    Ok(Found {
        areas: parse(answer),
        remark,
    })
}

/// An answer of Overpass with `out geom`. A query that runs out of time or memory still answers
/// with the status 200 and explains it in `remark`.
#[derive(Debug, Deserialize)]
struct Answer {
    #[serde(default)]
    elements: Vec<Element>,
    remark: Option<String>,
}

#[derive(Debug, Deserialize)]
struct Element {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    id: u64,
    #[serde(default)]
    tags: HashMap<String, String>,
    #[serde(default)]
    geometry: Vec<Position>,
    #[serde(default)]
    members: Vec<Member>,
}

#[derive(Debug, Deserialize)]
struct Member {
    #[serde(default)]
    role: String,
    #[serde(default)]
    geometry: Vec<Position>,
}

#[derive(Debug, Clone, Copy, Deserialize)]
struct Position {
    lat: f64,
    lon: f64,
}

/// The point of a position, x the longitude.
const fn point(position: &Position) -> (f64, f64) {
    (position.lon, position.lat)
}

/// The areas of the elements with a nature class and a closed shape.
fn parse(answer: Answer) -> Vec<Area> {
    answer
        .elements
        .into_iter()
        .filter_map(|element| {
            let class = class(&element.tags)?;
            let shape = match element.kind.as_str() {
                "way" => polygons(
                    vec![element.geometry.iter().map(point).collect()],
                    Vec::new(),
                ),
                "relation" => relation_shape(&element.members),
                _ => return None,
            };
            if shape.0.is_empty() {
                return None;
            }
            let name = element
                .tags
                .get("name")
                .map_or("unnamed area", String::as_str)
                .to_owned();
            Some(Area {
                source: AreaSource::Osm,
                class,
                name,
                id: format!("{}/{}", element.kind, element.id),
                shape,
            })
        })
        .collect()
}

/// The class of the tags. An area that is no national park and no nature reserve gives `None`.
pub(crate) fn class(tags: &HashMap<String, String>) -> Option<AreaClass> {
    let tag = |key: &str| tags.get(key).map(String::as_str);
    if tag("boundary") == Some("national_park") || tag("protect_class") == Some("2") {
        return Some(AreaClass::NationalPark);
    }
    (tag("leisure") == Some("nature_reserve")).then_some(AreaClass::NatureReserve)
}

/// The polygons of a multipolygon relation: the outer ways joined to rings, each with the inner
/// rings that lie in it.
fn relation_shape(members: &[Member]) -> MultiPolygon<f64> {
    let parts = |inner: bool| -> Vec<Vec<(f64, f64)>> {
        members
            .iter()
            .filter(|member| (member.role == "inner") == inner && !member.geometry.is_empty())
            .map(|member| member.geometry.iter().map(point).collect())
            .collect()
    };
    polygons(parts(false), parts(true))
}

/// The polygons of the rings of `outer`, each with the rings of `inner` whose first point lies
/// in it.
fn polygons(outer: Vec<Vec<(f64, f64)>>, inner: Vec<Vec<(f64, f64)>>) -> MultiPolygon<f64> {
    let inner = rings(inner);
    MultiPolygon::new(
        rings(outer)
            .into_iter()
            .map(|ring| {
                let exterior = LineString::from(ring);
                let plain = Polygon::new(exterior.clone(), Vec::new());
                let holes = inner
                    .iter()
                    .filter(|hole| {
                        hole.first()
                            .is_some_and(|&(x, y)| plain.intersects(&Point::new(x, y)))
                    })
                    .map(|hole| LineString::from(hole.clone()))
                    .collect();
                Polygon::new(exterior, holes)
            })
            .collect(),
    )
}

/// The closed rings of the ways: a way that ends where another way starts or ends joins it.
/// A ring that does not close drops.
fn rings(mut parts: Vec<Vec<(f64, f64)>>) -> Vec<Vec<(f64, f64)>> {
    let mut rings = Vec::new();
    while let Some(mut ring) = parts.pop() {
        while let (Some(&first), Some(&end)) = (ring.first(), ring.last()) {
            if ring.len() >= 4 && first == end {
                rings.push(ring);
                break;
            }
            let Some(index) = parts
                .iter()
                .position(|part| part.first() == Some(&end) || part.last() == Some(&end))
            else {
                break;
            };
            let mut next = parts.swap_remove(index);
            if next.first() != Some(&end) {
                next.reverse();
            }
            ring.extend(next.into_iter().skip(1));
        }
    }
    rings
}

#[cfg(test)]
mod tests;
