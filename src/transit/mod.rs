//! The trips by public transport: the plan request of Transitous (`api.transitous.org`, the MOTIS
//! 2 API), the read of its itineraries (`itinerary`), the stops near a point (`stops`) and the
//! URLs of bahn.de and l.de (`booking`).
//!
//! Transitous asks for no key. Its conditions ask for light use and a User-Agent with the app,
//! the version and a contact: `http::USER_AGENT`. The app shows a link to
//! `transitous.org/sources`.

pub(crate) mod booking;
pub(crate) mod itinerary;
pub(crate) mod stops;

use anyhow::Result;
use jiff::Timestamp;
use serde::Deserialize;
use tuilibr::time::Spoken;

use crate::{
    http,
    model::{Coordinate, Itinerary, Neighbours, Way},
};

/// The server of Transitous. A test points the session at its test server instead.
pub(crate) const SITE: &str = "https://api.transitous.org";
/// The text of the attribution in the bar of the Transport tab.
pub(crate) const SOURCES: &str = "transitous.org/sources";
const PLAN_PATH: &str = "/api/v1/plan";
/// The longest walk in seconds between a stop and the place at each end. The default of MOTIS is
/// 15 minutes, and the start of a trail often lies farther from a stop.
const WALK_SECONDS: &str = "1800";

/// One search: from a place to a place at a time.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Query {
    pub(crate) from: Coordinate,
    pub(crate) to: Coordinate,
    pub(crate) time: Timestamp,
    /// `true`: arrive by `time`. `false`: depart at `time`.
    pub(crate) arrive_by: bool,
}

/// A search of the Transport tab. The names of the two places go into the saved transport.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Search {
    pub(crate) origin: String,
    pub(crate) destination: String,
    pub(crate) query: Query,
    /// The way of a search that `gt` or `R` filled. A save of its result goes there. `None`
    /// saves a new transport without an adventure.
    pub(crate) way: Option<Way>,
    /// The date and the time of the way back of a search there and back. A save of the way
    /// there searches the way back at once.
    pub(crate) back: Option<Spoken>,
}

/// An itinerary of the answer, and its JSON as received, for the store.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Found {
    pub(crate) itinerary: Itinerary,
    pub(crate) json: String,
}

/// The itineraries of a search, and all itineraries of its three pages, among which the save
/// finds the connection before and after the picked one (`neighbours`).
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Plan {
    pub(crate) found: Vec<Found>,
    pub(crate) all: Vec<Found>,
}

impl From<Vec<Found>> for Plan {
    fn from(found: Vec<Found>) -> Self {
        Self {
            all: found.clone(),
            found,
        }
    }
}

impl Plan {
    /// The three pages in one: the last itinerary of the earlier page shows before the
    /// requested departure, the first of the later page after the requested arrival (the
    /// maintainer, 2026-12-09). An itinerary of another page that equals one of `main` drops out.
    fn joined(earlier: Vec<Found>, main: Vec<Found>, later: Vec<Found>, arrive_by: bool) -> Self {
        let other = |page: Vec<Found>| -> Vec<Found> {
            page.into_iter()
                .filter(|found| main.iter().all(|shown| shown.json != found.json))
                .collect()
        };
        let (earlier, later) = (other(earlier), other(later));
        let start = earlier.len() - usize::from(!arrive_by && !earlier.is_empty());
        let end = earlier.len() + main.len() + usize::from(arrive_by && !later.is_empty());
        let all: Vec<Found> = earlier.into_iter().chain(main).chain(later).collect();
        Self {
            found: all.get(start..end).map_or_default(<[Found]>::to_vec),
            all,
        }
    }
}

/// The rules of a connection that counts as the same as another, the closest first: the same
/// lines between the same stops, the same stops with any line (an ICE has a new number on each
/// run), the same kinds of rides. A connection of other rides never stands in (the maintainer,
/// 2026-12-09).
const SAME: [fn(&Itinerary, &Itinerary) -> bool; 3] = [
    |one, other| rides(one, true) == rides(other, true),
    |one, other| rides(one, false) == rides(other, false),
    |one, other| {
        one.rides()
            .map(|leg| &leg.mode)
            .eq(other.rides().map(|leg| &leg.mode))
    },
];

/// The rides of `itinerary` as their mode, their stops and, with `lines`, their line.
fn rides(itinerary: &Itinerary, lines: bool) -> Vec<(&str, Option<&str>, &str, &str)> {
    itinerary
        .rides()
        .map(|leg| {
            let line = leg.line.as_deref().filter(|_| lines);
            (
                leg.mode.as_str(),
                line,
                leg.from.name.as_str(),
                leg.to.name.as_str(),
            )
        })
        .collect()
}

/// The connection of `all` before and after `picked` that is the same connection at another
/// time: the closest rule of `SAME` that some connection meets, then the closest in time.
pub(crate) fn neighbours<'a>(picked: &Itinerary, all: &'a [Found]) -> Neighbours<&'a Found> {
    let mut earlier: Vec<&Found> = all
        .iter()
        .filter(|found| found.itinerary.departure < picked.departure)
        .collect();
    earlier.sort_by_key(|found| std::cmp::Reverse(found.itinerary.departure));
    let mut later: Vec<&Found> = all
        .iter()
        .filter(|found| found.itinerary.departure > picked.departure)
        .collect();
    later.sort_by_key(|found| found.itinerary.departure);
    let same = |candidates: &[&'a Found]| {
        SAME.iter().find_map(|same| {
            candidates
                .iter()
                .find(|found| same(&found.itinerary, picked))
                .copied()
        })
    };
    Neighbours {
        earlier: same(&earlier),
        later: same(&later),
    }
}

/// The answer keeps each itinerary as JSON, so the store gets it as received. The cursors ask
/// for the page before and after.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PlanJson {
    itineraries: Vec<serde_json::Value>,
    previous_page_cursor: Option<String>,
    next_page_cursor: Option<String>,
}

/// Asks Transitous for the itineraries of `query`, in the order of the answer, then for the page
/// before and the page after, so the list starts with the connection before the requested
/// departure and each itinerary has its neighbours (`Plan::joined`). A failed further page
/// only drops its neighbours. An itinerary that does not read drops out with a warning. The
/// plan fails only when no itinerary of the first page reads.
pub(crate) async fn plan(client: &reqwest::Client, site: &str, query: &Query) -> Result<Plan> {
    let (main, cursors) = page(client, site, query, None).await?;
    if main.is_empty() {
        return Ok(Plan::from(main));
    }
    let mut pages = Vec::new();
    for cursor in [cursors.earlier, cursors.later] {
        let found = match cursor {
            Some(cursor) => page(client, site, query, Some(&cursor)).await.map_or_else(
                |error| {
                    tracing::warn!(error = %format!("{error:#}"), "a further page of Transitous");
                    Vec::new()
                },
                |(found, _)| found,
            ),
            None => Vec::new(),
        };
        pages.push(found);
    }
    let later = pages.pop().unwrap_or_default();
    let earlier = pages.pop().unwrap_or_default();
    Ok(Plan::joined(earlier, main, later, query.arrive_by))
}

/// One page of the itineraries of `query`: the first without `cursor`, else the page of the
/// cursor. It gives the cursors of the pages before and after.
async fn page(
    client: &reqwest::Client,
    site: &str,
    query: &Query,
    cursor: Option<&str>,
) -> Result<(Vec<Found>, Neighbours<String>)> {
    let coordinate = |at: Coordinate| format!("{},{}", at.latitude, at.longitude);
    let from = coordinate(query.from);
    let to = coordinate(query.to);
    let time = query.time.to_string();
    let arrive_by = if query.arrive_by { "true" } else { "false" };
    let mut parameters = vec![
        ("fromPlace", from.as_str()),
        ("toPlace", &to),
        ("time", &time),
        ("arriveBy", arrive_by),
        ("maxPreTransitTime", WALK_SECONDS),
        ("maxPostTransitTime", WALK_SECONDS),
    ];
    parameters.extend(cursor.map(|cursor| ("pageCursor", cursor)));
    let url = http::url(site, PLAN_PATH, &parameters)?;
    let answer: PlanJson = http::get_json(client, url).await?;
    let cursors = Neighbours {
        earlier: answer.previous_page_cursor,
        later: answer.next_page_cursor,
    };
    let mut found = Vec::new();
    let mut first_error = None;
    for value in answer.itineraries {
        let json = value.to_string();
        match itinerary::from_value(value) {
            Ok(itinerary) => found.push(Found { itinerary, json }),
            Err(error) => {
                tracing::warn!(error = %format!("{error:#}"), "skip an itinerary of Transitous");
                first_error.get_or_insert(error);
            }
        }
    }
    match first_error {
        Some(error) if found.is_empty() => Err(error),
        _ => Ok((found, cursors)),
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::http::server::{Reply, Server};

    const PLAN: &str = include_str!("fixtures/plan.json");

    fn query() -> Query {
        Query {
            from: Coordinate {
                latitude: 51.2,
                longitude: 12.1,
            },
            to: Coordinate {
                latitude: 50.6,
                longitude: 10.9,
            },
            time: "2026-05-18T05:00:00Z".parse().unwrap(),
            arrive_by: false,
        }
    }

    fn client() -> reqwest::Client {
        http::http_client(Duration::from_secs(5)).unwrap()
    }

    #[tokio::test]
    async fn the_plan_sends_the_places_the_time_and_the_walks_and_reads_the_itineraries() {
        let server = Server::start(vec![("/api/v1/plan", Reply::ok(PLAN))]).await;
        let found = plan(&client(), server.base(), &query())
            .await
            .unwrap()
            .found;
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].itinerary.transfers, 1);
        assert_eq!(found[0].itinerary.legs.len(), 4);
        assert_eq!(found[1].itinerary.legs[0].line.as_deref(), Some("312"));
        let stored: serde_json::Value = serde_json::from_str(&found[0].json).unwrap();
        assert!(stored["legs"][0]["legGeometry"].is_object(), "{stored}");
        let request = &server.requests()[0];
        assert!(
            request.starts_with("/api/v1/plan?fromPlace=51.2%2C12.1&toPlace=50.6%2C10.9"),
            "{request}"
        );
        assert!(
            request.contains("time=2026-05-18T05%3A00%3A00Z&arriveBy=false"),
            "{request}"
        );
        assert!(
            request.contains("maxPreTransitTime=1800&maxPostTransitTime=1800"),
            "{request}"
        );
        assert!(
            server.heads()[0].contains(&format!("user-agent: {}", http::USER_AGENT)),
            "{}",
            server.heads()[0]
        );
    }

    #[tokio::test]
    async fn arrive_by_goes_into_the_request_and_an_error_names_the_host() {
        let server = Server::start(vec![("/api/v1/plan", Reply::status(500))]).await;
        let mut arrive = query();
        arrive.arrive_by = true;
        let error = plan(&client(), server.base(), &arrive).await.unwrap_err();
        assert!(
            format!("{error:#}").contains("HTTP status 500"),
            "{error:#}"
        );
        assert!(server.requests()[0].contains("arriveBy=true"));
    }

    #[tokio::test]
    async fn an_itinerary_that_does_not_read_drops_out_and_only_no_readable_one_fails() {
        let mut answer: serde_json::Value = serde_json::from_str(PLAN).unwrap();
        let itineraries = answer["itineraries"].as_array_mut().unwrap();
        let readable = itineraries.len();
        itineraries.insert(0, serde_json::json!({"startTime": "now"}));
        let server = Server::start(vec![("/api/v1/plan", Reply::ok(answer.to_string()))]).await;
        let found = plan(&client(), server.base(), &query())
            .await
            .unwrap()
            .found;
        assert_eq!(found.len(), readable);
        let body = r#"{"itineraries": [{"startTime": "now"}]}"#;
        let server = Server::start(vec![("/api/v1/plan", Reply::ok(body))]).await;
        let error = plan(&client(), server.base(), &query()).await.unwrap_err();
        assert!(
            format!("{error:#}").contains("read the itinerary"),
            "{error:#}"
        );
        // An answer without itineraries is no error: the tab says that it found no trip.
        let server =
            Server::start(vec![("/api/v1/plan", Reply::ok(r#"{"itineraries": []}"#))]).await;
        assert!(
            plan(&client(), server.base(), &query())
                .await
                .unwrap()
                .found
                .is_empty()
        );
    }

    /// An invented result whose JSON is `name`, so the tests tell the results apart.
    fn named(name: &str) -> Found {
        let answer: serde_json::Value = serde_json::from_str(PLAN).unwrap();
        let itinerary = itinerary::from_value(answer["itineraries"][0].clone()).unwrap();
        Found {
            itinerary,
            json: name.to_owned(),
        }
    }

    /// The names of `found`, in order.
    fn names(found: &[Found]) -> Vec<&str> {
        found.iter().map(|found| found.json.as_str()).collect()
    }

    #[test]
    fn a_departure_shows_the_last_earlier_connection_first_and_keeps_all_pages() {
        let page = |list: &[&str]| list.iter().map(|name| named(name)).collect::<Vec<_>>();
        let plan = Plan::joined(
            page(&["e1", "e2"]),
            page(&["m1", "m2"]),
            page(&["l1"]),
            false,
        );
        assert_eq!(names(&plan.found), ["e2", "m1", "m2"]);
        assert_eq!(names(&plan.all), ["e1", "e2", "m1", "m2", "l1"]);
        // An arrival shows the first later connection last.
        let plan = Plan::joined(
            page(&["e1"]),
            page(&["m1", "m2"]),
            page(&["l1", "l2"]),
            true,
        );
        assert_eq!(names(&plan.found), ["m1", "m2", "l1"]);
        // Without further pages, the list stays. A double drops out.
        let plan = Plan::joined(page(&["m1"]), page(&["m1"]), Vec::new(), false);
        assert_eq!(names(&plan.found), ["m1"]);
        assert_eq!(names(&plan.all), ["m1"]);
    }

    #[test]
    fn the_neighbours_are_the_same_lines_else_the_same_stops_else_the_same_kinds() {
        let at = |name: &str, minutes: i64| {
            let mut found = named(name);
            let shift = jiff::SignedDuration::from_mins(minutes);
            found.itinerary.departure = found.itinerary.departure.checked_add(shift).unwrap();
            found
        };
        let picked = at("picked", 0);
        let mut renamed = at("other number", -30);
        for leg in &mut renamed.itinerary.legs {
            leg.line = leg.line.as_ref().map(|line| format!("{line}0"));
        }
        let same = at("same", -60);
        let mut walk = at("walk only", -10);
        walk.itinerary.legs.retain(crate::model::Leg::is_walk);
        let all = [same, renamed.clone(), walk, picked.clone()];
        let found = neighbours(&picked.itinerary, &all);
        // The same lines win over a closer run with other numbers, and nothing comes later.
        assert_eq!(found.earlier.map(|found| found.json.as_str()), Some("same"));
        assert_eq!(found.later, None);
        // Without the same lines, the same stops count.
        let two = [renamed, picked.clone()];
        let found = neighbours(&picked.itinerary, &two);
        assert_eq!(
            found.earlier.map(|found| found.json.as_str()),
            Some("other number")
        );
    }

    #[tokio::test]
    async fn the_plan_asks_the_page_before_and_after_with_their_cursors() {
        let page = |name: &str| {
            let mut answer: serde_json::Value = serde_json::from_str(PLAN).unwrap();
            answer["itineraries"][0]["legs"][0]["routeShortName"] = name.into();
            answer["itineraries"] =
                serde_json::Value::Array(vec![answer["itineraries"][0].clone()]);
            answer.to_string()
        };
        let server = Server::start(vec![
            ("pageCursor=EARLIER", Reply::ok(page("early"))),
            ("pageCursor=LATER", Reply::status(500)),
            ("/api/v1/plan", Reply::ok(PLAN)),
        ])
        .await;
        let plan = plan(&client(), server.base(), &query()).await.unwrap();
        let requests = server.requests();
        assert_eq!(requests.len(), 3, "{requests:?}");
        assert!(requests[1].ends_with("&pageCursor=EARLIER%7C1779080000"));
        // The earlier connection comes first. The failed later page only drops its edge.
        assert_eq!(plan.found.len(), 3);
        assert!(plan.found[0].json.contains("early"));
        assert_eq!(plan.all.len(), 3);
    }
}
