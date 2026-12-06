//! The POIs along a track: the OSM tags of each category (`categories`, pure), the query of
//! Overpass with the simplified track (`query`, pure), the place of each POI along the full
//! track (`along`, pure) and the fetch. The fetch asks Overpass through the client of
//! `areas::overpass`, which lets one request run at a time and waits after a busy answer.

pub(crate) mod along;
pub(crate) mod categories;
pub(crate) mod facts;
pub(crate) mod query;

use std::{collections::HashMap, time::Duration};

use serde::Deserialize;

use crate::{
    areas::overpass::{self, Interpreter},
    config::PoisConfig,
    http,
    model::{Coordinate, Poi, PoiCategory},
};

/// The wait for one answer. Overpass stops a query after the 60 s of `[timeout:60]`, and a busy
/// server sent that remark after 94 s, so the wait is longer.
const TIMEOUT: Duration = Duration::from_secs(120);

/// The result of a fetch: the POIs by their metre, and a note when Overpass stopped early and
/// the list can miss POIs.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Fetched {
    pub(crate) pois: Vec<Poi>,
    pub(crate) note: Option<String>,
}

/// The POIs of the categories of `config` within its corridor of the track `lines`. A track
/// without a point, or a config without a category, asks nothing and finds nothing.
pub(crate) async fn fetch(
    interpreter: &Interpreter,
    lines: Vec<Vec<Coordinate>>,
    config: &PoisConfig,
) -> Result<Fetched, String> {
    // The simplification runs up to 40 times over each point of a long track.
    let (categories, corridor_m) = (config.categories.clone(), config.corridor_m);
    let (lines, queries) = tokio::task::spawn_blocking(move || {
        let queries = query::build(&lines, &categories, corridor_m);
        (lines, queries)
    })
    .await
    .map_err(|error| format!("build the query: {error}"))?;
    if queries.is_empty() {
        return Ok(Fetched::default());
    }
    if queries.len() > overpass::MOST_QUERIES {
        return Err(format!(
            "The track needs {} Overpass queries for the POIs, more than {}.",
            queries.len(),
            overpass::MOST_QUERIES
        ));
    }
    let client = http::http_client(TIMEOUT).map_err(|error| format!("{error:#}"))?;
    let mut found = Vec::new();
    // The queries go one after the other. `along::place` drops a POI that two queries find.
    for query in &queries {
        let answer: Answer = overpass::ask(&client, interpreter, &query.text)
            .await
            .map_err(|error| format!("Overpass does not answer: {error:#}"))?;
        // A remark ends the fetch: the session keeps the stored POIs, so more queries are waste.
        if let Some(remark) = &answer.remark {
            return Ok(Fetched {
                pois: Vec::new(),
                note: Some(format!(
                    "Overpass stopped early, so the list can miss POIs: {remark}."
                )),
            });
        }
        found.extend(candidates(answer, &config.categories));
    }
    let corridor_m = config.corridor_m;
    let pois = tokio::task::spawn_blocking(move || along::place(&lines, found, corridor_m))
        .await
        .map_err(|error| format!("place the POIs: {error}"))?;
    Ok(Fetched { pois, note: None })
}

/// An answer of Overpass with `out center`. A query that runs out of time or memory still
/// answers with the status 200 and explains it in `remark`.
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
    id: u64,
    lat: Option<f64>,
    lon: Option<f64>,
    center: Option<Position>,
    #[serde(default)]
    tags: HashMap<String, String>,
}

#[derive(Debug, Clone, Copy, Deserialize)]
struct Position {
    lat: f64,
    lon: f64,
}

/// The POIs of the answer with a wanted category and a position, not yet placed.
fn candidates(answer: Answer, categories: &[PoiCategory]) -> Vec<Poi> {
    answer
        .elements
        .into_iter()
        .filter_map(|mut element| {
            let category = categories::category_of(&element.tags, categories)?;
            let at = match (element.lat, element.lon, element.center) {
                (Some(latitude), Some(longitude), _) => Coordinate {
                    latitude,
                    longitude,
                },
                (_, _, Some(center)) => Coordinate {
                    latitude: center.lat,
                    longitude: center.lon,
                },
                _ => return None,
            };
            Some(Poi {
                osm_id: format!("{}/{}", element.kind, element.id),
                category,
                name: element.tags.remove("name"),
                at,
                at_m: 0,
                off_m: 0,
                opening_hours: element.tags.remove("opening_hours"),
                tags: facts::kept(&element.tags),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests;
