//! The Elevation API of Open-Meteo, for the points of a GPX file without `ele`. It needs no key.
//! One request takes up to 100 coordinates, and the answer is `{"elevation": [38.0, ...]}` in
//! the order of the request. The fill asks for about one point per 90 m and interpolates the
//! points between. A DEM tile of the offline directory answers first, and the API gets only the
//! points that no tile covers, and only when the offline rule allows the web.

use std::time::Duration;

use anyhow::ensure;
use serde::Deserialize;

use crate::{
    areas::sections::metres_along,
    http,
    model::Coordinate,
    offline::{Source, dem::Tiles},
};

/// The base URL of the Elevation API. The tests use the test server instead.
pub(crate) const BASE_URL: &str = "https://api.open-meteo.com";

/// The limit of coordinates per request in the docs of the API (checked on 2026-11-25).
const BATCH: usize = 100;

/// The metres between two asked points: about the resolution of the elevation model of the API.
const SPACING_M: f64 = 90.0;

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
/// error. The API gets the points of `asked`, and the points between two asked points take the
/// line between their values over the distance. A point next to an asked point without a value
/// gets `None`. With `offline`, the DEM tiles answer first. The API gets only the asked points
/// without a DEM value, and only when `offline.network` is `fallback`.
pub(crate) async fn elevations(
    client: &reqwest::Client,
    base: &str,
    coordinates: &[Coordinate],
    waits: &[Duration],
    offline: Option<&Source>,
) -> (Vec<Option<f64>>, Option<anyhow::Error>) {
    let along = metres_along(&[coordinates.to_vec()]).concat();
    let asked = asked(&along);
    let points: Vec<Coordinate> = asked.iter().map(|&index| coordinates[index]).collect();
    let (found, failure) = with_dem(client, base, &points, waits, offline).await;
    let mut values = vec![None; coordinates.len()];
    for (&index, &value) in asked.iter().zip(&found) {
        values[index] = value;
    }
    for (pair, ends) in asked.windows(2).zip(found.windows(2)) {
        let (&[from, to], &[Some(low), Some(high)]) = (pair, ends) else {
            continue;
        };
        // Points on one spot give a span of 0 and take the value of `from`.
        let span = (along[to] - along[from]).max(f64::MIN_POSITIVE);
        for index in from + 1..to {
            let share = (along[index] - along[from]) / span;
            values[index] = Some(share.mul_add(high - low, low));
        }
    }
    (values, failure)
}

/// The elevation of each point: the DEM value, else the API when the web is allowed.
async fn with_dem(
    client: &reqwest::Client,
    base: &str,
    points: &[Coordinate],
    waits: &[Duration],
    offline: Option<&Source>,
) -> (Vec<Option<f64>>, Option<anyhow::Error>) {
    let Some(source) = offline else {
        return ask_all(client, base, points, waits).await;
    };
    let directory = source.dem_directory();
    let owned = points.to_vec();
    // The decode of a tile takes tens of ms, so it stays off the async workers.
    let mut values = tokio::task::spawn_blocking(move || {
        let mut tiles = Tiles::new(&directory);
        owned
            .iter()
            .map(|&point| tiles.elevation(point))
            .collect::<Vec<_>>()
    })
    .await
    .unwrap_or_else(|_| vec![None; points.len()]);
    if !source.network_allowed() {
        return (values, None);
    }
    let missing: Vec<usize> = (0..points.len())
        .filter(|&index| values[index].is_none())
        .collect();
    let asked: Vec<Coordinate> = missing.iter().map(|&index| points[index]).collect();
    let (found, failure) = ask_all(client, base, &asked, waits).await;
    for (&index, value) in missing.iter().zip(found) {
        values[index] = value;
    }
    (values, failure)
}

/// The indexes of the points to ask: the first and the last point, a point `SPACING_M` or more
/// after the one asked before, and both ends of a step longer than `SPACING_M`, as between two
/// segments.
fn asked(along: &[f64]) -> Vec<usize> {
    let mut asked = Vec::new();
    let mut last = f64::NEG_INFINITY;
    for (index, &metres) in along.iter().enumerate() {
        let next = along
            .get(index + 1)
            .map_or(f64::INFINITY, |next| next - metres);
        if metres - last >= SPACING_M || next > SPACING_M {
            asked.push(index);
            last = metres;
        }
    }
    asked
}

/// The elevation of each coordinate, one request per `BATCH`, one after the other. A busy answer
/// waits as `waits` says. A failed batch gives `None` for its points and the next batches still
/// run, so one error keeps the values of the other batches. A batch that stays busy after all
/// waits stops the run, and the points of the batches left give `None`.
async fn ask_all(
    client: &reqwest::Client,
    base: &str,
    coordinates: &[Coordinate],
    waits: &[Duration],
) -> (Vec<Option<f64>>, Option<anyhow::Error>) {
    let mut values = Vec::with_capacity(coordinates.len());
    let mut failure = None;
    // A busy batch stops the run, also after an earlier error of another kind.
    let mut busy = false;
    for batch in coordinates.chunks(BATCH) {
        if busy {
            values.extend(std::iter::repeat_n(None, batch.len()));
            continue;
        }
        match batch_elevations(client, base, batch, waits).await {
            Ok(found) => values.extend(found.into_iter().map(Some)),
            Err(error) => {
                values.extend(std::iter::repeat_n(None, batch.len()));
                busy = http::busy(&error);
                failure.get_or_insert(error);
            }
        }
    }
    (values, failure)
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
    use crate::{
        config::{Network, OfflineConfig},
        http::server::{Reply, Server},
        paths::Paths,
    };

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
        elevations(&client(), base, &line(count), &[Duration::ZERO], None).await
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
    async fn close_points_ask_one_point_per_90_m_and_fill_the_points_between() {
        // 500 points 11 m apart: the old fill sent 5 requests.
        let close: Vec<Coordinate> = (0..500)
            .map(|index| Coordinate {
                latitude: 50.0 + f64::from(index) / 10_000.0,
                longitude: 10.0,
            })
            .collect();
        let count = asked(&metres_along(std::slice::from_ref(&close)).concat()).len();
        assert!((50..=60).contains(&count), "{count}");
        let ramp: Vec<String> = (0..count).map(|step| format!("{}.0", step * 10)).collect();
        let server = Server::start(vec![(
            "/v1/elevation",
            Reply::ok(format!("{{\"elevation\":[{}]}}", ramp.join(","))),
        )])
        .await;
        let (values, failure) = elevations(&client(), server.base(), &close, &[], None).await;
        assert!(failure.is_none());
        assert_eq!(server.requests().len(), 1);
        let values: Vec<f64> = values.into_iter().map(Option::unwrap).collect();
        assert_eq!(values.first(), Some(&0.0));
        assert_eq!(values.last().copied(), Some(((count - 1) * 10) as f64));
        for window in values.windows(3) {
            assert!(
                window[0] <= window[1] && window[1] <= window[2],
                "{window:?}"
            );
        }
    }

    #[test]
    fn a_step_longer_than_the_spacing_asks_both_of_its_ends() {
        assert_eq!(asked(&[0.0, 10.0, 20.0, 500.0, 510.0]), [0, 2, 3, 4]);
        assert_eq!(asked(&[0.0, 0.0, 0.0]), [0, 2]);
        assert!(asked(&[]).is_empty());
    }

    #[tokio::test]
    async fn a_busy_answer_is_asked_again_after_the_wait() {
        let server = Server::start(vec![("/v1/elevation", Reply::status(429))]).await;
        let (_, failure) = elevations(
            &client(),
            server.base(),
            &line(1),
            &[Duration::ZERO, Duration::ZERO],
            None,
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

    #[tokio::test]
    async fn a_busy_batch_after_another_error_stops_the_run() {
        let server = Server::start(vec![
            ("latitude=50.000000", Reply::status(400)),
            ("/v1/elevation", Reply::status(429)),
        ])
        .await;
        let (found, failure) = ask(server.base(), 350).await;
        assert!(failure.is_some());
        assert_eq!(found, vec![None; 350]);
        // The first batch fails once, the second stays busy after its wait, and no batch follows.
        assert_eq!(server.requests().len(), 3);
    }

    /// A source with the invented tile `N50E010` (lat 50.5 to 51, lon 10 to 11) and the rule.
    fn source(dir: &std::path::Path, network: Network) -> Source {
        let config = OfflineConfig {
            network,
            ..OfflineConfig::default()
        };
        let source = Source::new(&Paths::below(dir), &config);
        std::fs::create_dir_all(source.dem_directory()).unwrap();
        std::fs::write(
            source.dem_directory().join("N50E010.tif"),
            crate::offline::dem::fixture::tile(),
        )
        .unwrap();
        source
    }

    /// Two points on the tile and one south of it, each far from the others.
    fn spread() -> Vec<Coordinate> {
        [(50.9, 10.1), (50.9, 10.2), (50.4, 10.1)]
            .map(|(latitude, longitude)| Coordinate {
                latitude,
                longitude,
            })
            .to_vec()
    }

    #[tokio::test]
    async fn the_dem_answers_without_a_request() {
        let dir = tempfile::tempdir().unwrap();
        let server = Server::start(vec![]).await;
        let source = source(dir.path(), Network::Fallback);
        let points = &spread()[..2];
        let (values, failure) =
            elevations(&client(), server.base(), points, &[], Some(&source)).await;
        assert!(failure.is_none());
        assert!(values.iter().all(Option::is_some), "{values:?}");
        assert!(server.requests().is_empty());
    }

    #[tokio::test]
    async fn only_the_points_outside_the_dem_ask_the_api() {
        let dir = tempfile::tempdir().unwrap();
        let server = Server::start(vec![(
            "/v1/elevation",
            Reply::ok(r#"{"elevation":[42.0]}"#),
        )])
        .await;
        let source = source(dir.path(), Network::Fallback);
        let (values, failure) =
            elevations(&client(), server.base(), &spread(), &[], Some(&source)).await;
        assert!(failure.is_none());
        assert_eq!(values[2], Some(42.0));
        assert!(values[..2].iter().all(Option::is_some));
        let requests = server.requests();
        assert_eq!(requests.len(), 1);
        assert!(requests[0].contains("latitude=50.4"), "{requests:?}");
        assert!(!requests[0].contains("50.9"), "{requests:?}");
    }

    #[tokio::test]
    async fn the_rule_never_keeps_the_api_out_of_the_fill() {
        let dir = tempfile::tempdir().unwrap();
        let server = Server::start(vec![]).await;
        let source = source(dir.path(), Network::Never);
        let (values, failure) =
            elevations(&client(), server.base(), &spread(), &[], Some(&source)).await;
        assert!(failure.is_none());
        assert_eq!(values[2], None);
        assert!(values[..2].iter().all(Option::is_some));
        assert!(server.requests().is_empty());
    }

    #[tokio::test]
    async fn without_tiles_the_api_answers_for_every_point() {
        let dir = tempfile::tempdir().unwrap();
        let server = Server::start(vec![(
            "/v1/elevation",
            Reply::ok(r#"{"elevation":[1.0,2.0,3.0]}"#),
        )])
        .await;
        let source = Source::new(&Paths::below(dir.path()), &OfflineConfig::default());
        let (values, _) = elevations(&client(), server.base(), &spread(), &[], Some(&source)).await;
        assert_eq!(values, [Some(1.0), Some(2.0), Some(3.0)]);
        assert_eq!(server.requests().len(), 1);
    }
}
