//! The Elevation API of Open-Meteo, for the points of a GPX file without `ele`. It needs no key.
//! One request takes up to 100 coordinates, and the answer is `{"elevation": [38.0, ...]}` in
//! the order of the request.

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

/// The elevation of each coordinate in metres, in the order of `coordinates`. The requests run
/// one after the other, so a long track does not flood the free API.
pub(crate) async fn elevations(
    client: &reqwest::Client,
    base: &str,
    coordinates: &[Coordinate],
) -> anyhow::Result<Vec<f64>> {
    let mut values = Vec::with_capacity(coordinates.len());
    for batch in coordinates.chunks(BATCH) {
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
        let answer: Answer = http::get_json(client, url).await?;
        ensure!(
            answer.elevation.len() == batch.len(),
            "Open-Meteo sent {} elevations for {} points",
            answer.elevation.len(),
            batch.len()
        );
        values.extend(answer.elevation);
    }
    Ok(values)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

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

    #[tokio::test]
    async fn the_request_lists_the_coordinates_and_the_answer_keeps_their_order() {
        let server = Server::start(vec![(
            "/v1/elevation",
            Reply::ok(r#"{"elevation":[101.5,102.0]}"#),
        )])
        .await;
        let values = elevations(&client(), server.base(), &line(2))
            .await
            .unwrap();
        assert_eq!(values, [101.5, 102.0]);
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
        let values = elevations(&client(), server.base(), &line(200))
            .await
            .unwrap();
        assert_eq!(values.len(), 200);
        assert_eq!(server.requests().len(), 2);
    }

    #[tokio::test]
    async fn a_short_answer_and_an_error_status_are_errors() {
        let server =
            Server::start(vec![("/v1/elevation", Reply::ok(r#"{"elevation":[1.0]}"#))]).await;
        let error = elevations(&client(), server.base(), &line(2))
            .await
            .unwrap_err();
        assert!(
            error.to_string().contains("1 elevations for 2 points"),
            "{error}"
        );
        let server = Server::start(vec![(
            "/v1/elevation",
            Reply::status(400).body(r#"{"error":true,"reason":"Latitude must be in range"}"#),
        )])
        .await;
        let error = elevations(&client(), server.base(), &line(1))
            .await
            .unwrap_err();
        assert!(
            format!("{error:#}").contains("Latitude must be in range"),
            "{error:#}"
        );
    }
}
