//! The stops near a point: the reverse geocode of Transitous with `type=STOP`. `gt` puts the
//! start and the end of a track on a stop, because a search from a raw point walks at most
//! `WALK_SECONDS` and finds no trip at many trails.

use anyhow::Result;
use serde::Deserialize;

use crate::{geo::search::Hit, http, model::Coordinate, tracks::stats::distance};

const REVERSE_PATH: &str = "/api/v1/reverse-geocode";

/// The most stops that the picker shows.
const MOST_STOPS: usize = 8;

/// A stop of the answer.
#[derive(Deserialize)]
struct StopJson {
    name: String,
    lat: f64,
    lon: f64,
    #[serde(default)]
    areas: Vec<AreaJson>,
}

/// An area of a stop. The default area is the town.
#[derive(Deserialize)]
struct AreaJson {
    name: String,
    #[serde(default)]
    default: bool,
}

/// The stops near `at`, the nearest first, as hits of the place search with the town as the
/// region. Two feeds can name one stop twice, for example `Bad Schandau Elbkai` and
/// `Bad Schandau,Elbkai`: the second drops.
pub(crate) async fn stops(
    client: &reqwest::Client,
    site: &str,
    at: Coordinate,
) -> Result<Vec<Hit>> {
    let place = format!("{},{}", at.latitude, at.longitude);
    let url = http::url(site, REVERSE_PATH, &[("place", &place), ("type", "STOP")])?;
    let answer: Vec<StopJson> = http::get_json(client, url).await?;
    Ok(nearest(answer, at))
}

/// The distinct stops of `answer`, the nearest to `at` first, at most `MOST_STOPS`.
fn nearest(answer: Vec<StopJson>, at: Coordinate) -> Vec<Hit> {
    let key = |name: &str| -> String {
        name.chars()
            .filter(|character| character.is_alphanumeric())
            .flat_map(char::to_lowercase)
            .collect()
    };
    let mut stops: Vec<(f64, Hit)> = Vec::new();
    for stop in answer {
        if stops
            .iter()
            .any(|(_, hit)| key(&hit.name) == key(&stop.name))
        {
            continue;
        }
        let point = Coordinate {
            latitude: stop.lat,
            longitude: stop.lon,
        };
        let town = stop
            .areas
            .into_iter()
            .find(|area| area.default)
            .map(|area| area.name);
        let hit = Hit {
            name: stop.name,
            region: town,
            country: None,
            country_code: None,
            latitude: stop.lat,
            longitude: stop.lon,
            timezone: None,
        };
        stops.push((distance(at, point), hit));
    }
    stops.sort_by(|(first, _), (second, _)| first.total_cmp(second));
    stops
        .into_iter()
        .take(MOST_STOPS)
        .map(|(_, hit)| hit)
        .collect()
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::http::server::{Reply, Server};

    const ANSWER: &str = r#"[
        {"type":"STOP","name":"Example Village Station","lat":50.92,"lon":14.16,
         "areas":[{"name":"Saxony","default":false},{"name":"Example Village","default":true}]},
        {"type":"STOP","name":"Example Village Quay","lat":50.9171,"lon":14.1501,
         "areas":[{"name":"Example Village","default":true}]},
        {"type":"STOP","name":"Example Village,Quay","lat":50.9171,"lon":14.1502}
    ]"#;

    const AT: Coordinate = Coordinate {
        latitude: 50.917,
        longitude: 14.15,
    };

    #[tokio::test]
    async fn the_stops_come_nearest_first_with_the_town_and_without_doubles() {
        let server = Server::start(vec![(REVERSE_PATH, Reply::ok(ANSWER))]).await;
        let client = http::http_client(Duration::from_secs(5)).unwrap();
        let hits = stops(&client, server.base(), AT).await.unwrap();
        let names: Vec<String> = hits.iter().map(Hit::description).collect();
        assert_eq!(
            names,
            [
                "Example Village Quay, Example Village",
                "Example Village Station, Example Village"
            ]
        );
        let request = &server.requests()[0];
        assert!(
            request.contains("place=50.917%2C14.15&type=STOP"),
            "{request}"
        );
    }

    #[tokio::test]
    async fn an_error_of_the_server_is_the_error() {
        let server = Server::start(vec![(REVERSE_PATH, Reply::status(500))]).await;
        let client = http::http_client(Duration::from_secs(5)).unwrap();
        stops(&client, server.base(), AT).await.unwrap_err();
    }
}
