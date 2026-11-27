//! The protected areas of OSM from the Overpass API: `boundary=protected_area`,
//! `boundary=national_park` and `leisure=nature_reserve` in the box of the track.
//!
//! The usage policy of `overpass-api.de` asks for fewer than 10 000 requests and less than 1 GB
//! a day, and gives each client a few slots. An answer with the status 429 means that no slot is
//! free, and 504 means that the server is at capacity. glisr sends one request per fetch, and
//! `ask` lets one request of the areas or of the POIs run at a time, with a User-Agent that
//! names glisr. After 429 or 504, `ask` waits and asks again.

use std::{collections::HashMap, time::Duration};

use anyhow::{Context, Result};
use geo::{Intersects, LineString, MultiPolygon, Point, Polygon};
use serde::{Deserialize, de::DeserializeOwned};
use tokio::sync::Semaphore;

use super::sections::Area;
use crate::{
    http,
    model::{AreaClass, AreaSource, Coordinate},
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

/// The attribution of the OSM areas below the map.
pub(crate) const ATTRIBUTION: &str = "© OpenStreetMap contributors";

/// The protection classes of nature, `1a` to `6`. A water or a cultural class is no area of
/// this list.
const NATURE_CLASSES: [&str; 8] = ["1", "1a", "1b", "2", "3", "4", "5", "6"];

/// The query of the areas in the box `(south,west,north,east)`, with the full geometry.
fn query((south_west, north_east): (Coordinate, Coordinate)) -> String {
    let bbox = format!(
        "({},{},{},{})",
        south_west.latitude, south_west.longitude, north_east.latitude, north_east.longitude
    );
    let filters = [
        "[\"boundary\"=\"protected_area\"]",
        "[\"boundary\"=\"national_park\"]",
        "[\"leisure\"=\"nature_reserve\"]",
    ];
    let mut lines = vec!["[out:json][timeout:60];(".to_owned()];
    for filter in filters {
        lines.push(format!("way{filter}{bbox};relation{filter}{bbox};"));
    }
    lines.push(");out geom;".to_owned());
    lines.concat()
}

/// The areas of an answer, and the remark of a query that stopped early.
#[derive(Debug)]
pub(crate) struct Found {
    pub(crate) areas: Vec<Area>,
    /// Overpass answers with the status 200 and a remark after a timeout or without memory. The
    /// areas can then miss some or all, so the fetch stores none of them.
    pub(crate) remark: Option<String>,
}

/// The areas in the box.
pub(crate) async fn areas(
    client: &reqwest::Client,
    interpreter: &Interpreter,
    bounds: (Coordinate, Coordinate),
) -> Result<Found> {
    let mut answer: Answer = ask(client, interpreter, &query(bounds))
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

    #[test]
    fn the_query_asks_for_the_three_tags_in_the_box() {
        let text = query((
            Coordinate {
                latitude: 50.0,
                longitude: 10.0,
            },
            Coordinate {
                latitude: 50.2,
                longitude: 10.3,
            },
        ));
        assert!(text.starts_with("[out:json]"));
        assert!(text.contains("relation[\"leisure\"=\"nature_reserve\"](50,10,50.2,10.3);"));
        assert!(text.ends_with("out geom;"));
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
