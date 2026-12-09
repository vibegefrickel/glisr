//! The closest name for coordinates from Nominatim of OpenStreetMap. The usage policy allows
//! one request a second and requires a User-Agent that names glisr (`http::USER_AGENT`).

use anyhow::bail;
use serde::Deserialize;

use crate::{
    http,
    model::{Place, with_region},
};

/// The base URL of Nominatim. The tests use the test server instead.
pub(crate) const BASE_URL: &str = "https://nominatim.openstreetmap.org";

/// Zoom 13 gives the town, the village or the hamlet of a spot. A lower zoom drops the village
/// of a hiking spot from the address.
const ZOOM: &str = "13";

/// The name, the region and the country of the closest place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ClosestName {
    pub(crate) name: String,
    /// The state.
    pub(crate) region: Option<String>,
    pub(crate) country: Option<String>,
}

impl ClosestName {
    /// Gives the place the name with the region, and the country.
    pub(crate) fn name_place(self, place: &mut Place) {
        place.name = Some(with_region(self.name, self.region.as_deref()));
        place.country = self.country;
    }
}

#[derive(Debug, Deserialize)]
struct Answer {
    address: Option<Address>,
    /// If Nominatim finds nothing, it answers with an `error` text.
    error: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
struct Address {
    city: Option<String>,
    town: Option<String>,
    village: Option<String>,
    hamlet: Option<String>,
    state: Option<String>,
    country: Option<String>,
}

impl Answer {
    /// The village, else the town, else the city, else the hamlet: the most specific place that a
    /// hiker knows. A village of a town (Großbothen of Grimma) keeps its own name. No such name is
    /// an error: the place keeps its coordinates as its name.
    fn into_closest_name(self) -> anyhow::Result<ClosestName> {
        if let Some(error) = self.error {
            bail!("Nominatim has no place here: {error}");
        }
        let address = self.address.unwrap_or_default();
        let Some(name) = address
            .village
            .or(address.town)
            .or(address.city)
            .or(address.hamlet)
        else {
            bail!("Nominatim has no town or village here");
        };
        Ok(ClosestName {
            name: super::plain(name),
            region: address.state.map(super::plain),
            country: address.country.map(super::plain),
        })
    }
}

/// The closest place of the offline file. The read blocks, so it runs on a thread of the blocking
/// pool.
pub(crate) async fn offline_reverse(
    offline: Option<&crate::offline::Source>,
    latitude: f64,
    longitude: f64,
) -> anyhow::Result<Option<ClosestName>> {
    let Some(offline) = offline.cloned() else {
        return Ok(None);
    };
    Ok(tokio::task::spawn_blocking(move || {
        super::local::reverse(Some(&offline), latitude, longitude)
    })
    .await?)
}

/// Asks the offline file, then Nominatim, for the closest town or village. Nominatim answers only
/// outside the offline data. The caller asks once for a place and keeps the result in the store.
pub(crate) async fn reverse(
    client: &reqwest::Client,
    base: &str,
    latitude: f64,
    longitude: f64,
    offline: Option<&crate::offline::Source>,
) -> anyhow::Result<ClosestName> {
    if let Some(answer) = offline_reverse(offline, latitude, longitude).await? {
        return Ok(answer);
    }
    let url = http::url(
        base,
        "/reverse",
        &[
            ("lat", &latitude.to_string()),
            ("lon", &longitude.to_string()),
            ("format", "jsonv2"),
            ("accept-language", "en"),
            ("zoom", ZOOM),
        ],
    )?;
    let answer: Answer = http::get_json(client, url).await?;
    answer.into_closest_name()
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::http::server::{Reply, Server};

    const LEIPZIG: &str = include_str!("fixtures/reverse_leipzig.json");
    const WEISSENBACH: &str = include_str!("fixtures/reverse_weissenbach.json");

    async fn lookup(body: &str) -> anyhow::Result<ClosestName> {
        let server = Server::start(vec![("/reverse", Reply::ok(body))]).await;
        let client = http::http_client(Duration::from_secs(5)).unwrap();
        reverse(&client, server.base(), 51.3396, 12.3713, None).await
    }

    #[tokio::test]
    async fn the_offline_file_answers_without_a_request() {
        use crate::{
            model::Coordinate,
            offline::{self, feature::Place},
            paths::Paths,
        };
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::below(dir.path());
        let leipzig = Place {
            name: "Leipzig".to_owned(),
            kind: "city".to_owned(),
            at: Coordinate {
                latitude: 51.34,
                longitude: 12.37,
            },
            population: 600_000,
        };
        let poly = "t\n1\n 10.0 50.0\n 15.0 50.0\n 15.0 52.0\n 10.0 52.0\n 10.0 50.0\nEND\nEND\n";
        offline::write_test_file(&paths, vec![leipzig], poly);
        let source = offline::Source::new(&paths);
        let server = Server::start(vec![("/reverse", Reply::ok(WEISSENBACH))]).await;
        let client = http::http_client(Duration::from_secs(5)).unwrap();
        let closest = reverse(&client, server.base(), 51.35, 12.38, Some(&source))
            .await
            .unwrap();
        assert_eq!(closest.name, "Leipzig");
        assert_eq!(closest.region.as_deref(), Some("Sachsen"));
        assert!(server.heads().is_empty());
        // Far outside the coverage, the fallback asks Nominatim.
        reverse(&client, server.base(), 40.0, 3.0, Some(&source))
            .await
            .unwrap();
        assert_eq!(server.heads().len(), 1);
    }

    #[tokio::test]
    async fn a_name_loses_its_control_characters() {
        let body = r#"{"address":{"village":"Dorf\u001b[2J","state":"Land\t","country":"X"}}"#;
        let closest = lookup(body).await.unwrap();
        assert_eq!(closest.name, "Dorf[2J");
        assert_eq!(closest.region.as_deref(), Some("Land"));
    }

    #[test]
    fn the_base_url_is_nominatim() {
        assert_eq!(BASE_URL, "https://nominatim.openstreetmap.org");
    }

    #[tokio::test]
    async fn leipzig_is_a_city_in_saxony() {
        let closest = lookup(LEIPZIG).await.unwrap();
        assert_eq!(closest.name, "Leipzig");
        assert_eq!(closest.region.as_deref(), Some("Saxony"));
        assert_eq!(closest.country.as_deref(), Some("Germany"));
    }

    #[tokio::test]
    async fn weissenbach_is_a_village_in_tyrol() {
        let closest = lookup(WEISSENBACH).await.unwrap();
        assert_eq!(closest.name, "Weißenbach am Lech");
        assert_eq!(closest.region.as_deref(), Some("Tyrol"));
        assert_eq!(closest.country.as_deref(), Some("Austria"));
    }

    #[test]
    fn a_closest_name_fills_the_place() {
        let mut place = Place {
            latitude: 47.4,
            longitude: 10.4467,
            name: None,
            country: None,
            starred: true,
        };
        ClosestName {
            name: "Dorf".to_owned(),
            region: Some("Region".to_owned()),
            country: None,
        }
        .name_place(&mut place);
        assert_eq!(place.title(), "Dorf, Region");
        assert!(place.starred);
    }

    #[tokio::test]
    async fn a_village_and_a_hamlet_count_as_a_name() {
        let village = lookup(r#"{"address":{"village":"Dorf","state":"S"}}"#)
            .await
            .unwrap();
        assert_eq!(village.name, "Dorf");
        assert_eq!(village.region.as_deref(), Some("S"));
        assert_eq!(village.country, None);
        let hamlet = lookup(r#"{"address":{"hamlet":"Weiler"}}"#).await.unwrap();
        assert_eq!(hamlet.name, "Weiler");
        assert_eq!(hamlet.region, None);
    }

    #[tokio::test]
    async fn the_village_comes_before_the_town_and_the_city() {
        let body =
            r#"{"address":{"hamlet":"d","village":"Großbothen","town":"Grimma","city":"a"}}"#;
        assert_eq!(lookup(body).await.unwrap().name, "Großbothen");
        let body = r#"{"address":{"hamlet":"d","town":"Grimma","city":"a"}}"#;
        assert_eq!(lookup(body).await.unwrap().name, "Grimma");
        let body = r#"{"address":{"hamlet":"d","city":"a"}}"#;
        assert_eq!(lookup(body).await.unwrap().name, "a");
    }

    #[tokio::test]
    async fn an_address_without_a_town_is_an_error() {
        let body = r#"{"address":{"county":"Kreis","state":"Bavaria","country":"Germany"}}"#;
        let error = lookup(body).await.unwrap_err();
        assert!(format!("{error}").contains("no town or village"));
        lookup("{}").await.unwrap_err();
    }

    #[tokio::test]
    async fn an_answer_with_an_error_text_is_an_error() {
        let error = lookup(r#"{"error":"Unable to geocode"}"#)
            .await
            .unwrap_err();
        assert!(format!("{error}").contains("Unable to geocode"));
    }

    #[tokio::test]
    async fn the_request_has_the_coordinates_the_format_and_the_language() {
        let server = Server::start(vec![("/reverse", Reply::ok(LEIPZIG))]).await;
        let client = http::http_client(Duration::from_secs(5)).unwrap();
        reverse(&client, server.base(), 48.771, -9.882, None)
            .await
            .unwrap();
        let requests = server.requests();
        for part in [
            "lat=48.771",
            "lon=-9.882",
            "format=jsonv2",
            "accept-language=en",
            "zoom=13",
        ] {
            assert!(requests[0].contains(part), "{part} in {}", requests[0]);
        }
    }

    #[tokio::test]
    async fn a_status_429_is_an_error() {
        let server = Server::start(vec![("/reverse", Reply::status(429))]).await;
        let client = http::http_client(Duration::from_secs(5)).unwrap();
        let error = reverse(&client, server.base(), 1.0, 2.0, None)
            .await
            .unwrap_err();
        assert!(format!("{error:#}").contains("429"));
    }
}
