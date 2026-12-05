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
    model::{Coordinate, Itinerary, Way},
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

/// The answer keeps each itinerary as JSON, so the store gets it as received.
#[derive(Deserialize)]
struct PlanJson {
    itineraries: Vec<serde_json::Value>,
}

/// Asks Transitous for the itineraries of `query`, in the order of the answer. An itinerary
/// that does not read drops out with a warning. The plan fails only when no itinerary reads.
pub(crate) async fn plan(
    client: &reqwest::Client,
    site: &str,
    query: &Query,
) -> Result<Vec<Found>> {
    let coordinate = |at: Coordinate| format!("{},{}", at.latitude, at.longitude);
    let from = coordinate(query.from);
    let to = coordinate(query.to);
    let time = query.time.to_string();
    let arrive_by = if query.arrive_by { "true" } else { "false" };
    let url = http::url(
        site,
        PLAN_PATH,
        &[
            ("fromPlace", &from),
            ("toPlace", &to),
            ("time", &time),
            ("arriveBy", arrive_by),
            ("maxPreTransitTime", WALK_SECONDS),
            ("maxPostTransitTime", WALK_SECONDS),
        ],
    )?;
    let answer: PlanJson = http::get_json(client, url).await?;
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
        _ => Ok(found),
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
        let found = plan(&client(), server.base(), &query()).await.unwrap();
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
        let found = plan(&client(), server.base(), &query()).await.unwrap();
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
                .is_empty()
        );
    }
}
