//! The Elevation API of Open-Meteo, for the points of a GPX file without `ele`. It needs no key.
//! One request takes up to 100 coordinates, and the answer is `{"elevation": [38.0, ...]}` in
//! the order of the request.

use std::time::Duration;

use anyhow::ensure;
use serde::Deserialize;

use crate::{http, model::Coordinate};

/// The base URL of the Elevation API. The tests use the test server instead.
pub(crate) const BASE_URL: &str = "https://api.open-meteo.com";

/// The limit of coordinates per request in the docs of the API (checked on 2026-11-25).
const BATCH: usize = 100;

#[derive(Deserialize)]
struct Answer {
    elevation: Vec<f64>,
}

/// The waits after a busy answer (429, 502, 504) of the API, one request each.
pub(crate) const WAITS: [Duration; 3] = [
    Duration::from_secs(1),
    Duration::from_secs(3),
    Duration::from_secs(10),
];

/// The elevation of each coordinate in metres, in the order of `coordinates`, and the first
/// error. The requests run one after the other, and a busy answer waits as `waits` says. A failed
/// batch gives `None` for its points and the next batches still run, so one error keeps the
/// values of the other batches. A batch that stays busy after all waits stops the run, and the
/// points of the batches left give `None`.
pub(crate) async fn elevations(
    client: &reqwest::Client,
    base: &str,
    coordinates: &[Coordinate],
    waits: &[Duration],
) -> (Vec<Option<f64>>, Option<anyhow::Error>) {
    let mut values = Vec::with_capacity(coordinates.len());
    let mut failure = None;
    for batch in coordinates.chunks(BATCH) {
        if failure.as_ref().is_some_and(still_busy) {
            values.extend(std::iter::repeat_n(None, batch.len()));
            continue;
        }
        match batch_elevations(client, base, batch, waits).await {
            Ok(found) => values.extend(found.into_iter().map(Some)),
            Err(error) => {
                values.extend(std::iter::repeat_n(None, batch.len()));
                failure.get_or_insert(error);
            }
        }
    }
    (values, failure)
}

/// Tells if the error is a busy status that the waits did not clear. `get_json_with_backoff`
/// gives the status only in the text of the error.
fn still_busy(error: &anyhow::Error) -> bool {
    let text = format!("{error:#}");
    ["429", "502", "504"]
        .iter()
        .any(|status| text.contains(&format!("HTTP status {status}")))
}

/// One request for up to `BATCH` coordinates.
async fn batch_elevations(
    client: &reqwest::Client,
    base: &str,
    batch: &[Coordinate],
    waits: &[Duration],
) -> anyhow::Result<Vec<f64>> {
    let join = |part: fn(&Coordinate) -> f64| {
        batch
            .iter()
            .map(|coordinate| format!("{:.6}", part(coordinate)))
            .collect::<Vec<_>>()
            .join(",")
    };
    let latitudes = join(|coordinate| coordinate.latitude);
    let longitudes = join(|coordinate| coordinate.longitude);
    let url = http::url(
        base,
        "/v1/elevation",
        &[("latitude", &latitudes), ("longitude", &longitudes)],
    )?;
    let answer: Answer = http::get_json_with_backoff(client, url, waits).await?;
    ensure!(
        answer.elevation.len() == batch.len(),
        "Open-Meteo sent {} elevations for {} points",
        answer.elevation.len(),
        batch.len()
    );
    Ok(answer.elevation)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::server::{Reply, Server};

    fn client() -> reqwest::Client {
        http::http_client(Duration::from_secs(5)).unwrap()
    }

    fn line(count: usize) -> Vec<Coordinate> {
        (0..count)
            .map(|index| Coordinate {
                latitude: 50.0 + index as f64 / 1000.0,
                longitude: 10.0,
            })
            .collect()
    }

    #[test]
    fn the_base_url_is_open_meteo() {
        assert_eq!(BASE_URL, "https://api.open-meteo.com");
    }

    async fn ask(base: &str, count: usize) -> (Vec<Option<f64>>, Option<anyhow::Error>) {
        elevations(&client(), base, &line(count), &[Duration::ZERO]).await
    }

    #[tokio::test]
    async fn the_request_lists_the_coordinates_and_the_answer_keeps_their_order() {
        let server = Server::start(vec![(
            "/v1/elevation",
            Reply::ok(r#"{"elevation":[101.5,102.0]}"#),
        )])
        .await;
        let (values, failure) = ask(server.base(), 2).await;
        assert!(failure.is_none());
        assert_eq!(values, [Some(101.5), Some(102.0)]);
        let request = &server.requests()[0];
        assert!(
            request.contains("latitude=50.000000%2C50.001000"),
            "{request}"
        );
        assert!(
            request.contains("longitude=10.000000%2C10.000000"),
            "{request}"
        );
    }

    #[tokio::test]
    async fn a_long_track_takes_one_request_per_100_points() {
        let hundred = format!("{{\"elevation\":[{}]}}", vec!["1.0"; 100].join(","));
        let server = Server::start(vec![("/v1/elevation", Reply::ok(hundred))]).await;
        let (values, failure) = ask(server.base(), 200).await;
        assert!(failure.is_none());
        assert_eq!(values.len(), 200);
        assert_eq!(server.requests().len(), 2);
    }

    #[tokio::test]
    async fn a_short_answer_and_an_error_status_are_errors() {
        let server =
            Server::start(vec![("/v1/elevation", Reply::ok(r#"{"elevation":[1.0]}"#))]).await;
        let (values, failure) = ask(server.base(), 2).await;
        assert_eq!(values, [None, None]);
        let error = failure.unwrap();
        assert!(
            error.to_string().contains("1 elevations for 2 points"),
            "{error}"
        );
        let server = Server::start(vec![(
            "/v1/elevation",
            Reply::status(400).body(r#"{"error":true,"reason":"Latitude must be in range"}"#),
        )])
        .await;
        let error = ask(server.base(), 1).await.1.unwrap();
        assert!(
            format!("{error:#}").contains("Latitude must be in range"),
            "{error:#}"
        );
    }

    #[tokio::test]
    async fn a_failed_middle_batch_keeps_the_values_of_the_other_batches() {
        let values = |count: usize| {
            Reply::ok(format!(
                "{{\"elevation\":[{}]}}",
                vec!["5.0"; count].join(",")
            ))
        };
        let server = Server::start(vec![
            ("latitude=50.100000", Reply::status(400)),
            ("latitude=50.200000", values(50)),
            ("/v1/elevation", values(100)),
        ])
        .await;
        let (found, failure) = ask(server.base(), 250).await;
        assert!(failure.is_some());
        assert_eq!(found.len(), 250);
        assert_eq!(found.iter().filter(|value| value.is_some()).count(), 150);
        assert!(found[..100].iter().all(Option::is_some));
        assert!(found[100..200].iter().all(Option::is_none));
        assert!(found[200..].iter().all(Option::is_some));
        assert_eq!(server.requests().len(), 3);
    }

    #[tokio::test]
    async fn a_busy_answer_is_asked_again_after_the_wait() {
        let server = Server::start(vec![("/v1/elevation", Reply::status(429))]).await;
        let (_, failure) = elevations(
            &client(),
            server.base(),
            &line(1),
            &[Duration::ZERO, Duration::ZERO],
        )
        .await;
        assert!(failure.is_some());
        assert_eq!(server.requests().len(), 3);
    }

    #[tokio::test]
    async fn a_batch_that_stays_busy_stops_the_run() {
        let server = Server::start(vec![("/v1/elevation", Reply::status(429))]).await;
        let (found, failure) = ask(server.base(), 350).await;
        assert!(failure.is_some());
        assert_eq!(found, vec![None; 350]);
        // The first batch asks once and once again after its one wait, and no batch follows.
        assert_eq!(server.requests().len(), 2);
    }
}
