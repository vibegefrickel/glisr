//! The stops near a point: the reverse geocode of Transitous with `type=STOP`. `gt` puts the
//! start and the end of a track on a stop, because a search from a raw point walks at most
//! `WALK_SECONDS` and finds no trip at many trails. The stations and places of a name: the
//! geocode of Transitous, for the place search of the Transport tab.

use anyhow::Result;
use serde::Deserialize;

use crate::{geo::search::Hit, http, model::Coordinate, tracks::stats::distance};

const REVERSE_PATH: &str = "/api/v1/reverse-geocode";
const GEOCODE_PATH: &str = "/api/v1/geocode";

/// A place of the geocode this near a stop drops: the building, the platforms and the shops of
/// a station.
const NEAR_STOP_METRES: f64 = 500.0;

/// The most stops that the picker shows.
const MOST_STOPS: usize = 8;

/// A stop or a place of the answer.
#[derive(Deserialize)]
struct StopJson {
    /// `STOP`, `PLACE` or `ADDRESS`.
    #[serde(rename = "type", default)]
    kind: String,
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
/// region, one per name (`distinct`).
pub(crate) async fn stops(
    client: &reqwest::Client,
    site: &str,
    at: Coordinate,
) -> Result<Vec<Hit>> {
    let place = format!("{},{}", at.latitude, at.longitude);
    let url = http::url(
        site,
        REVERSE_PATH,
        &[("place", &place), ("type", "STOP"), ("language", "en")],
    )?;
    Ok(nearest(named(client, url).await?, at))
}

/// The stations and places of `name`: the stops first, one per name, then the places that are
/// not near a stop, each in the order of the answer, with the town as the region.
pub(crate) async fn geocode(client: &reqwest::Client, site: &str, name: &str) -> Result<Vec<Hit>> {
    let url = http::url(site, GEOCODE_PATH, &[("text", name), ("language", "en")])?;
    Ok(stops_first(named(client, url).await?))
}

/// The entries of the answer at `url` with a name. Transitous can send a stop with the name
/// `""`, and the picker would show it as an empty row.
async fn named(client: &reqwest::Client, url: reqwest::Url) -> Result<Vec<StopJson>> {
    let mut answer: Vec<StopJson> = http::get_json(client, url).await?;
    answer.retain(|entry| !entry.name.trim().is_empty());
    Ok(answer)
}

/// The distinct stops of `answer`, then its places farther than `NEAR_STOP_METRES` from each
/// stop. Two stops of one name in two towns both stay.
fn stops_first(answer: Vec<StopJson>) -> Vec<Hit> {
    let (stops, places): (Vec<StopJson>, Vec<StopJson>) =
        answer.into_iter().partition(|entry| entry.kind == "STOP");
    let mut hits = distinct(stops, NEAR_STOP_METRES);
    let points: Vec<Coordinate> = hits.iter().map(point).collect();
    hits.extend(places.into_iter().map(hit).filter(|place| {
        points
            .iter()
            .all(|&stop| distance(stop, point(place)) > NEAR_STOP_METRES)
    }));
    hits
}

/// The distinct stops of `answer`, the nearest to `at` first, at most `MOST_STOPS`.
fn nearest(answer: Vec<StopJson>, at: Coordinate) -> Vec<Hit> {
    let from = |stop: &StopJson| {
        distance(
            at,
            Coordinate {
                latitude: stop.lat,
                longitude: stop.lon,
            },
        )
    };
    let mut stops = answer;
    stops.sort_by(|first, second| from(first).total_cmp(&from(second)));
    let mut hits = distinct(stops, f64::INFINITY);
    hits.truncate(MOST_STOPS);
    hits
}

/// The hits of `answer` in its order. Two feeds can name one stop twice, for example
/// `Bad Schandau Elbkai` and `Bad Schandau,Elbkai`: the second drops when it is `within` metres
/// of the first.
fn distinct(answer: Vec<StopJson>, within: f64) -> Vec<Hit> {
    let key = |name: &str| -> String {
        name.chars()
            .filter(|character| character.is_alphanumeric())
            .flat_map(char::to_lowercase)
            .collect()
    };
    let mut hits: Vec<Hit> = Vec::new();
    for stop in answer {
        let stop = hit(stop);
        let double = |kept: &Hit| {
            key(&kept.name) == key(&stop.name) && distance(point(kept), point(&stop)) <= within
        };
        if !hits.iter().any(double) {
            hits.push(stop);
        }
    }
    hits
}

/// The entry of the answer as a hit of the place search, with the town as the region.
fn hit(stop: StopJson) -> Hit {
    let town = stop
        .areas
        .into_iter()
        .find(|area| area.default)
        .map(|area| area.name);
    Hit {
        name: stop.name,
        region: town,
        country: None,
        country_code: None,
        latitude: stop.lat,
        longitude: stop.lon,
        timezone: None,
    }
}

/// The point of a hit.
const fn point(hit: &Hit) -> Coordinate {
    Coordinate {
        latitude: hit.latitude,
        longitude: hit.longitude,
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::http::server::{Reply, Server};

    const ANSWER: &str = r#"[
        {"type":"STOP","name":"","lat":50.917,"lon":14.15},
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
            request.contains("place=50.917%2C14.15&type=STOP&language=en"),
            "{request}"
        );
    }

    #[tokio::test]
    async fn of_two_stops_with_one_name_the_nearest_stays() {
        let answer = r#"[
            {"type":"STOP","name":"Kirche","lat":50.9361,"lon":14.15},
            {"type":"STOP","name":"Kirche","lat":50.9184,"lon":14.15}
        ]"#;
        let server = Server::start(vec![(REVERSE_PATH, Reply::ok(answer))]).await;
        let client = http::http_client(Duration::from_secs(5)).unwrap();
        let hits = stops(&client, server.base(), AT).await.unwrap();
        assert_eq!(hits.len(), 1);
        assert!((hits[0].latitude - 50.9184).abs() < 1e-9);
    }

    const GEOCODE: &str = include_str!("fixtures/geocode.json");

    #[tokio::test]
    async fn the_geocode_gives_the_stops_first_without_doubles_and_platforms_of_each_town() {
        let server = Server::start(vec![(GEOCODE_PATH, Reply::ok(GEOCODE))]).await;
        let client = http::http_client(Duration::from_secs(5)).unwrap();
        let hits = geocode(&client, server.base(), "Fernhill Hbf")
            .await
            .unwrap();
        let names: Vec<String> = hits.iter().map(Hit::description).collect();
        assert_eq!(
            names,
            [
                "Fernhill Central Station, Fernhill",
                "Fernhill North",
                "Fernhill Central Station, Brookvale",
                "Fernhill Castle, Fernhill"
            ]
        );
        let request = &server.requests()[0];
        assert!(request.contains("text=Fernhill+Hbf"), "{request}");
        // glisr is English only, so the areas come as `Germany`, not as `Deutschland`.
        assert!(request.contains("language=en"), "{request}");
        assert!(
            server.heads()[0].contains(&format!("user-agent: {}", http::USER_AGENT)),
            "{:?}",
            server.heads()
        );
    }

    #[tokio::test]
    async fn an_error_of_the_server_is_the_error() {
        let server = Server::start(vec![(REVERSE_PATH, Reply::status(500))]).await;
        let client = http::http_client(Duration::from_secs(5)).unwrap();
        stops(&client, server.base(), AT).await.unwrap_err();
    }
}
