//! The protected areas of OSM from the Overpass API: `boundary=protected_area`,
//! `boundary=national_park` and `leisure=nature_reserve` along the parts of the track abroad.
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
//! POIs run at a time, with a User-Agent that names glisr. After 429, 502 or 504, `ask` waits and
//! asks again.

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

/// The interpreter of the main Overpass instance.
pub(crate) const INTERPRETER: &str = "https://overpass-api.de/api/interpreter";

/// The waits after a busy answer before the next try. After the last wait, the status is the
/// error, and `r` asks again.
const BACKOFF: [Duration; 2] = [Duration::from_secs(15), Duration::from_secs(45)];

/// The one request to Overpass that runs now. The fetches of the areas and of the POIs share it.
static SLOT: Semaphore = Semaphore::const_new(1);

/// An Overpass interpreter and the waits after a busy answer. A test points it at the test
/// server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Interpreter {
    pub(crate) url: String,
    pub(crate) waits: Vec<Duration>,
}

impl Default for Interpreter {
    fn default() -> Self {
        Self {
            url: INTERPRETER.to_owned(),
            waits: BACKOFF.to_vec(),
        }
    }
}

impl Interpreter {
    /// The interpreter below the base URL of the test server, without a wait.
    #[cfg(test)]
    pub(crate) fn below(base: &str) -> Self {
        Self {
            url: format!("{base}/overpass"),
            waits: Vec::new(),
        }
    }
}

/// The answer of `query`. The request waits for the slot, so one request runs at a time. The
/// query goes as the form field `data` of a POST request, which Overpass accepts, so a long
/// line of a track does not meet the limit of a request line.
pub(crate) async fn ask<T: DeserializeOwned>(
    client: &reqwest::Client,
    interpreter: &Interpreter,
    query: &str,
) -> Result<T> {
    let _slot = SLOT
        .acquire()
        .await
        .context("wait for the slot of Overpass")?;
    let url = reqwest::Url::parse(&interpreter.url)
        .with_context(|| format!("build the URL {}", interpreter.url))?;
    http::post_form_with_backoff(client, url, &[("data", query)], &interpreter.waits).await
}

/// The attribution of the OSM areas and the POIs in the data sources of the help.
pub(crate) const ATTRIBUTION: &str = "© OpenStreetMap contributors";

/// The protection classes of nature, `1a` to `6`. A water or a cultural class is no area of
/// this list.
const NATURE_CLASSES: [&str; 8] = ["1", "1a", "1b", "2", "3", "4", "5", "6"];

/// The tag filters of the protected areas. Each filter repeats the line of each part, so two
/// filters keep more points of the line than one filter per tag.
const FILTERS: [&str; 2] = [
    "[\"boundary\"~\"^(protected_area|national_park)$\"]",
    "[\"leisure\"=\"nature_reserve\"]",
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

/// The queries of `queries` within `limit` bytes.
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

/// The class of the tags. A protected area of another class than nature gives `None`.
fn class(tags: &HashMap<String, String>) -> Option<AreaClass> {
    let tag = |key: &str| tags.get(key).map(String::as_str);
    let protect_class = tag("protect_class");
    if tag("boundary") == Some("national_park") || protect_class == Some("2") {
        return Some(AreaClass::NationalPark);
    }
    if tag("leisure") == Some("nature_reserve") {
        return Some(AreaClass::NatureReserve);
    }
    let nature = protect_class.is_none_or(|class| NATURE_CLASSES.contains(&class));
    (tag("boundary") == Some("protected_area") && nature).then_some(AreaClass::ProtectedArea)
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
mod tests {
    use serde_json::{Value, json};

    use super::*;

    fn answer(elements: &Value) -> Answer {
        serde_json::from_value(json!({ "elements": elements })).unwrap()
    }

    fn positions(points: &[(f64, f64)]) -> Value {
        Value::Array(
            points
                .iter()
                .map(|&(lon, lat)| json!({ "lat": lat, "lon": lon }))
                .collect(),
        )
    }

    const SQUARE: [(f64, f64); 5] = [
        (10.0, 50.0),
        (10.1, 50.0),
        (10.1, 50.1),
        (10.0, 50.1),
        (10.0, 50.0),
    ];

    fn at(latitude: f64, longitude: f64) -> Coordinate {
        Coordinate {
            latitude,
            longitude,
        }
    }

    #[test]
    fn the_query_asks_along_each_part_and_for_the_areas_that_hold_its_start() {
        assert_eq!(queries(&[]), Ok(Vec::new()));
        let morning = vec![at(50.0, 10.0), at(50.01, 10.01), at(50.0, 10.02)];
        let evening = vec![at(52.5, 13.4), at(52.51, 13.41)];
        let texts = queries(&[morning, evening]).unwrap();
        let first = "(around:5,50.00000,10.00000,50.01000,10.01000,50.00000,10.02000)";
        let second = "(around:5,52.50000,13.40000,52.51000,13.41000)";
        let boundary = "[\"boundary\"~\"^(protected_area|national_park)$\"]";
        let reserve = "[\"leisure\"=\"nature_reserve\"]";
        assert_eq!(
            texts,
            [format!(
                "[out:json][timeout:60];\
                 (is_in(50.00000,10.00000);is_in(52.50000,13.40000);)->.holders;(\
                 wr{boundary}(pivot.holders);wr{boundary}{first};wr{boundary}{second};\
                 wr{reserve}(pivot.holders);wr{reserve}{first};wr{reserve}{second};\
                 );out geom;"
            )]
        );
    }

    #[test]
    fn many_parts_ask_at_most_eight_holders_spread_over_the_parts() {
        // 40 short parts, each 0.1° east of the one before.
        let parts: Vec<Vec<Coordinate>> = (0..40)
            .map(|index| {
                let west = 5.0 + f64::from(index) / 10.0;
                vec![at(45.0, west), at(45.01, west + 0.01)]
            })
            .collect();
        let texts = queries(&parts).unwrap();
        assert_eq!(texts.len(), 1);
        let text = &texts[0];
        assert_eq!(text.matches("is_in(").count(), HOLDERS);
        for index in [0, 5, 10, 35] {
            let start = corridor::positions(&parts[index][..1], ",", ",");
            assert!(
                text.contains(&format!("is_in({start});")),
                "{index}: {text}"
            );
        }
        assert!(!text.contains("is_in(45.00000,5.10000);"));
        assert!(corridor::encoded_len(text) <= QUERY_LIMIT);
    }

    #[test]
    fn a_query_over_the_limit_is_the_error() {
        let parts = vec![vec![at(45.0, 5.0), at(45.01, 5.01)]];
        let error = queries_within(&parts, 100).unwrap_err();
        assert!(
            error.starts_with("The Overpass query of the 1 parts abroad takes"),
            "{error}"
        );
        assert!(error.ends_with("more than 100."), "{error}");
    }

    #[test]
    fn a_long_part_simplifies_until_the_query_fits_and_the_radius_covers_it() {
        // A zigzag of 20 000 points to the east, 0.0005° apart, with a swing of 0.001° north.
        let zigzag: Vec<Coordinate> = (0..20_000)
            .map(|index| {
                let north = if index % 2 == 0 { 0.0 } else { 0.001 };
                at(45.0 + north, 5.0 + f64::from(index) * 0.0005)
            })
            .collect();
        let texts = queries(&[zigzag]).unwrap();
        assert_eq!(texts.len(), 1);
        let text = &texts[0];
        assert!(corridor::encoded_len(text) <= QUERY_LIMIT);
        assert!(text.starts_with("[out:json][timeout:60];(is_in(45.00000,5.00000);)->.holders;"));
        assert_eq!(text.matches("(around:").count(), 2);
        // The zigzag swings 111 m, so the radius covers about 111 m.
        let radius: u32 = text
            .split("(around:")
            .nth(1)
            .and_then(|rest| rest.split(',').next())
            .unwrap()
            .parse()
            .unwrap();
        assert!((110..130).contains(&radius), "{radius}");
    }

    /// A zigzag of `count` points to the east, 0.005° apart, with a swing of 0.01° (1.1 km)
    /// north. A simplification that drops a point leaves a point of the track 500 m or more away.
    fn wide_zigzag(count: u32) -> Vec<Coordinate> {
        (0..count)
            .map(|index| {
                let north = if index % 2 == 0 { 0.0 } else { 0.01 };
                at(45.0 + north, 5.0 + f64::from(index) * 0.005)
            })
            .collect()
    }

    #[test]
    fn a_wide_track_splits_into_queries_that_each_ask_for_the_holder_of_their_start() {
        let texts = queries(&[wide_zigzag(2000)]).unwrap();
        assert!((2..=MOST_QUERIES).contains(&texts.len()), "{}", texts.len());
        assert!(texts[0].contains("is_in(45.00000,5.00000);"));
        for text in &texts {
            assert!(corridor::encoded_len(text) <= QUERY_LIMIT);
            assert_eq!(text.matches("is_in(").count(), 1);
        }
        assert_ne!(texts[0], texts[1]);
    }

    #[test]
    fn a_track_that_needs_too_many_queries_is_the_error() {
        let error = queries_within(&[wide_zigzag(1000)], 2000).unwrap_err();
        assert!(error.starts_with("The track abroad needs"), "{error}");
        assert!(
            error.ends_with(&format!("more than {MOST_QUERIES}.")),
            "{error}"
        );
    }

    #[test]
    fn a_closed_way_gives_an_area_of_its_class() {
        let areas = parse(answer(&json!([
            { "type": "way", "id": 11, "tags": { "leisure": "nature_reserve", "name": "Invented Marsh" }, "geometry": positions(&SQUARE) },
            { "type": "way", "id": 12, "tags": { "boundary": "national_park" }, "geometry": positions(&SQUARE) },
            { "type": "way", "tags": { "boundary": "protected_area", "protect_class": "5" }, "geometry": positions(&SQUARE) },
        ])));
        let classes: Vec<AreaClass> = areas.iter().map(|area| area.class).collect();
        assert_eq!(
            classes,
            [
                AreaClass::NatureReserve,
                AreaClass::NationalPark,
                AreaClass::ProtectedArea
            ]
        );
        assert_eq!(areas[0].name, "Invented Marsh");
        assert_eq!(areas[1].name, "unnamed area");
        assert_eq!(areas[0].source, AreaSource::Osm);
        let ids: Vec<&str> = areas.iter().map(|area| area.id.as_str()).collect();
        assert_eq!(ids, ["way/11", "way/12", "way/0"]);
    }

    #[test]
    fn a_water_class_an_open_way_and_a_node_drop() {
        let open = &SQUARE[..3];
        let areas = parse(answer(&json!([
            { "type": "way", "tags": { "boundary": "protected_area", "protect_class": "12" }, "geometry": positions(&SQUARE) },
            { "type": "way", "tags": { "leisure": "nature_reserve" }, "geometry": positions(open) },
            { "type": "node", "tags": { "leisure": "nature_reserve" } },
            { "type": "way", "tags": { "highway": "path" }, "geometry": positions(&SQUARE) },
        ])));
        assert!(areas.is_empty());
    }

    #[test]
    fn a_relation_joins_its_outer_ways_and_keeps_its_hole() {
        let north = [(10.0, 50.0), (10.1, 50.0), (10.1, 50.1)];
        // The second way runs backwards, so the join turns it round.
        let south = [(10.0, 50.0), (10.0, 50.1), (10.1, 50.1)];
        let hole = [
            (10.04, 50.04),
            (10.06, 50.04),
            (10.06, 50.06),
            (10.04, 50.04),
        ];
        let areas = parse(answer(&json!([{
            "type": "relation",
            "tags": { "boundary": "protected_area", "name": "Invented Forest" },
            "members": [
                { "type": "way", "role": "outer", "geometry": positions(&north) },
                { "type": "way", "role": "outer", "geometry": positions(&south) },
                { "type": "way", "role": "inner", "geometry": positions(&hole) },
                { "type": "node", "role": "label" },
            ]
        }])));
        assert_eq!(areas.len(), 1);
        let polygon = &areas[0].shape.0[0];
        assert_eq!(polygon.exterior().0.len(), 5);
        assert_eq!(polygon.interiors().len(), 1);
        assert!(!areas[0].shape.intersects(&Point::new(10.05, 50.045)));
        assert!(areas[0].shape.intersects(&Point::new(10.08, 50.08)));
    }
}
