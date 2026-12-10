//! The POIs along a track: the OSM tags of each category (`categories`, pure), the query of
//! Overpass with the simplified track (`query`, pure), the place of each POI along the full
//! track (`along`, pure) and the fetch. The fetch asks Overpass through the client of
//! `areas::overpass`, which lets one request run at a time and waits after a busy answer.

pub(crate) mod along;
pub(crate) mod categories;
pub(crate) mod facts;
mod local;
pub(crate) mod query;

use std::collections::HashMap;

use serde::Deserialize;

use crate::{
    areas::overpass::{self, Interpreter},
    config::PoisConfig,
    http,
    model::{Coordinate, Poi, PoiCategory},
    offline::Source,
};

/// The result of a fetch: the POIs by their metre, and a note when Overpass stopped early and
/// the list can miss POIs.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Fetched {
    pub(crate) pois: Vec<Poi>,
    pub(crate) note: Option<String>,
    /// `true` when the fetch asked Overpass. Only then does `r` wait for the pause.
    pub(crate) web: bool,
}

/// The work of the blocking task: the track, the POIs of the offline file, and the queries for
/// the parts that only Overpass can answer.
struct Prepared {
    lines: Vec<Vec<Coordinate>>,
    found: Vec<Poi>,
    queries: Vec<crate::areas::corridor::Query>,
}

/// The POIs of the categories of `config` within its corridor of the track `lines`. The offline
/// file answers for the parts inside its coverage, and Overpass for the rest. Without an offline
/// file, Overpass answers for the whole track. A track without a point, or a config without a
/// category, asks nothing and finds nothing.
pub(crate) async fn fetch(
    interpreter: &Interpreter,
    lines: Vec<Vec<Coordinate>>,
    config: &PoisConfig,
    offline: Option<&Source>,
) -> Result<Fetched, String> {
    // The simplification runs up to 40 times over each point of a long track.
    let (categories, corridor_m) = (config.categories.clone(), config.corridor_m);
    let source = offline.cloned();
    let Prepared {
        lines,
        mut found,
        queries,
    } = tokio::task::spawn_blocking(move || {
        prepare(lines, &categories, corridor_m, source.as_ref())
    })
    .await
    .map_err(|error| format!("build the query: {error}"))?;
    if queries.is_empty() && found.is_empty() {
        return Ok(Fetched {
            pois: Vec::new(),
            note: None,
            web: false,
        });
    }
    // A track over `MOST_QUERIES` sends no request, so `r` needs no pause after it.
    let over = queries.len() > overpass::MOST_QUERIES;
    let web = !over && !queries.is_empty();
    let mut note = None;
    let client = http::http_client(overpass::TIMEOUT).map_err(|error| format!("{error:#}"))?;
    let problem = if over {
        let text = format!(
            "The track needs {} Overpass queries for the POIs, more than {}.",
            queries.len(),
            overpass::MOST_QUERIES
        );
        Some((text, true))
    } else {
        ask_all(&client, interpreter, &queries, config, &mut found).await
    };
    if let Some((text, is_error)) = problem {
        // The offline POIs win: a failed web part leaves them in the result with the note.
        if found.is_empty() {
            return if is_error {
                Err(text)
            } else {
                Ok(Fetched {
                    pois: Vec::new(),
                    note: Some(text),
                    web,
                })
            };
        }
        note = Some(text);
    }
    let corridor_m = config.corridor_m;
    let pois = tokio::task::spawn_blocking(move || along::place(&lines, found, corridor_m))
        .await
        .map_err(|error| format!("place the POIs: {error}"))?;
    Ok(Fetched { pois, note, web })
}

/// Asks the queries one after the other and adds the POIs to `found`. `along::place` drops a POI
/// that two queries find. The result is the text of the problem that ended the fetch, and whether
/// it is an error. A remark ends the fetch, because more queries are waste.
async fn ask_all(
    client: &reqwest::Client,
    interpreter: &Interpreter,
    queries: &[crate::areas::corridor::Query],
    config: &PoisConfig,
    found: &mut Vec<Poi>,
) -> Option<(String, bool)> {
    for query in queries {
        let answer: Answer = match overpass::ask(client, interpreter, &query.text).await {
            Ok(answer) => answer,
            Err(error) => return Some((format!("Overpass does not answer: {error:#}"), true)),
        };
        if let Some(remark) = &answer.remark {
            let text = format!("Overpass stopped early, so the list can miss POIs: {remark}.");
            return Some((text, false));
        }
        found.extend(candidates(answer, &config.categories));
    }
    None
}

/// The offline read and the queries of the rest of the track. A missing file or a failed read
/// leaves the whole track to Overpass.
fn prepare(
    lines: Vec<Vec<Coordinate>>,
    categories: &[PoiCategory],
    corridor_m: u32,
    source: Option<&Source>,
) -> Prepared {
    let local = source.and_then(Source::open).and_then(|offline| {
        local::read(&offline, &lines, categories, corridor_m)
            .inspect_err(|error| tracing::warn!("read the offline POIs: {error:#}"))
            .ok()
    });
    let (found, web_lines) = local.map_or_else(
        || (Vec::new(), lines.clone()),
        |local| (local.found, local.outside),
    );
    Prepared {
        queries: query::build(&web_lines, categories, corridor_m),
        lines,
        found,
    }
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
            // The order of `ALL` decides, as in the offline file, then the config filters.
            let category = categories::category_of(&element.tags)
                .filter(|category| categories.contains(category))?;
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
