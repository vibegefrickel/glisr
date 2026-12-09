//! The place search of Open-Meteo.

use serde::Deserialize;

use crate::{
    http,
    model::{Place, with_region},
};

/// The base URL of the geocoding API. The tests use the test server instead.
pub(crate) const BASE_URL: &str = "https://geocoding-api.open-meteo.com";

/// The number of hits that the dialog shows.
const COUNT: &str = "8";

/// One hit of the search.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub(crate) struct Hit {
    pub(crate) name: String,
    /// The state or the admin1 area.
    #[serde(rename = "admin1")]
    pub(crate) region: Option<String>,
    pub(crate) country: Option<String>,
    pub(crate) country_code: Option<String>,
    pub(crate) latitude: f64,
    pub(crate) longitude: f64,
    pub(crate) timezone: Option<String>,
}

impl Hit {
    /// The hit without control characters in its texts.
    fn plain(self) -> Self {
        Self {
            name: super::plain(self.name),
            region: self.region.map(super::plain),
            country: self.country.map(super::plain),
            country_code: self.country_code.map(super::plain),
            timezone: self.timezone.map(super::plain),
            ..self
        }
    }

    /// The place of the hit. A new place is not starred.
    pub(crate) fn to_place(&self) -> Place {
        Place {
            latitude: self.latitude,
            longitude: self.longitude,
            name: Some(with_region(self.name.clone(), self.region.as_deref())),
            country: self.country.clone(),
            starred: false,
        }
    }

    /// The coordinates with 4 decimals, as the title of a place writes them.
    pub(crate) fn coordinates(&self) -> String {
        self.to_place().coordinates()
    }

    /// The name, the region and the country, for example `Talheim, Example Region, Germany`.
    pub(crate) fn description(&self) -> String {
        let parts: Vec<&str> = [
            Some(&self.name),
            self.region.as_ref(),
            self.country.as_ref(),
        ]
        .into_iter()
        .flatten()
        .filter(|part| !part.is_empty())
        .map(String::as_str)
        .collect();
        parts.join(", ")
    }

    /// The text of a result line: the description, then the coordinates.
    pub(crate) fn label(&self) -> String {
        format!("{} · {}", self.description(), self.coordinates())
    }
}

/// When nothing matches, the answer has no `results` key.
#[derive(Debug, Deserialize)]
struct Answer {
    #[serde(default)]
    results: Vec<Hit>,
}

/// The names and the countries are in English. No hit is an empty list, not an error.
pub(crate) async fn search(
    client: &reqwest::Client,
    base: &str,
    text: &str,
) -> anyhow::Result<Vec<Hit>> {
    let url = http::url(
        base,
        "/v1/search",
        &[("name", text), ("count", COUNT), ("language", "en")],
    )?;
    let answer: Answer = http::get_json(client, url).await?;
    Ok(answer.results.into_iter().map(Hit::plain).collect())
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::http::server::{Reply, Server};

    const LEIPZIG: &str = include_str!("fixtures/search_leipzig.json");

    fn client() -> reqwest::Client {
        http::http_client(Duration::from_secs(5)).unwrap()
    }

    #[test]
    fn the_base_url_is_the_geocoding_api() {
        assert_eq!(BASE_URL, "https://geocoding-api.open-meteo.com");
    }

    #[tokio::test]
    async fn the_search_for_leipzig_gives_the_hits_of_the_fixture() {
        let server = Server::start(vec![("/v1/search", Reply::ok(LEIPZIG))]).await;
        let hits = search(&client(), server.base(), "Leipzig").await.unwrap();
        assert_eq!(hits.len(), 8);
        let leipzig = &hits[0];
        assert_eq!(leipzig.name, "Leipzig");
        assert_eq!(leipzig.region.as_deref(), Some("Saxony"));
        assert_eq!(leipzig.country.as_deref(), Some("Germany"));
        assert_eq!(leipzig.country_code.as_deref(), Some("DE"));
        assert!((leipzig.latitude - 51.33962).abs() < 1e-9);
        assert!((leipzig.longitude - 12.37129).abs() < 1e-9);
        assert_eq!(leipzig.timezone.as_deref(), Some("Europe/Berlin"));
        assert_eq!(hits[1].region.as_deref(), Some("Saskatchewan"));
        assert_eq!(hits[2].name, "Leipzig Bluff");
        assert_eq!(hits[2].timezone.as_deref(), Some("Australia/Hobart"));
    }

    #[tokio::test]
    async fn the_request_has_the_text_the_count_and_the_language() {
        let server = Server::start(vec![("/v1/search", Reply::ok(LEIPZIG))]).await;
        search(&client(), server.base(), "Bad Ems").await.unwrap();
        let requests = server.requests();
        assert_eq!(requests.len(), 1);
        for part in ["name=Bad+Ems", "count=8", "language=en"] {
            assert!(requests[0].contains(part), "{part} in {}", requests[0]);
        }
    }

    #[tokio::test]
    async fn an_answer_without_results_is_an_empty_list() {
        let body = r#"{"generationtime_ms":0.5}"#;
        let server = Server::start(vec![("/v1/search", Reply::ok(body))]).await;
        assert!(
            search(&client(), server.base(), "Xyzzy")
                .await
                .unwrap()
                .is_empty()
        );
    }

    #[tokio::test]
    async fn a_hit_without_the_optional_fields_parses() {
        let body = r#"{"results":[{"name":"Nowhere","latitude":1.5,"longitude":-2.5}]}"#;
        let server = Server::start(vec![("/v1/search", Reply::ok(body))]).await;
        let hits = search(&client(), server.base(), "Nowhere").await.unwrap();
        assert_eq!(hits[0].region, None);
        assert_eq!(hits[0].country, None);
        assert_eq!(hits[0].timezone, None);
    }

    #[tokio::test]
    async fn a_hit_loses_the_control_characters_of_its_texts() {
        let body = r#"{"results":[{"name":"Evil\u001b]0;x\u0007","admin1":"Re\ngion",
            "latitude":1.5,"longitude":-2.5}]}"#;
        let server = Server::start(vec![("/v1/search", Reply::ok(body))]).await;
        let hits = search(&client(), server.base(), "Evil").await.unwrap();
        assert_eq!(hits[0].name, "Evil]0;x");
        assert_eq!(hits[0].region.as_deref(), Some("Region"));
    }

    #[test]
    fn a_hit_becomes_a_place_and_a_label() {
        let hit = Hit {
            name: "Talheim".to_owned(),
            region: Some("Example Region".to_owned()),
            country: Some("Germany".to_owned()),
            country_code: Some("DE".to_owned()),
            latitude: 48.771,
            longitude: 9.882,
            timezone: None,
        };
        let place = hit.to_place();
        assert_eq!(place.title(), "Talheim, Example Region");
        assert_eq!(place.country.as_deref(), Some("Germany"));
        assert!(!place.starred);
        assert_eq!(
            hit.label(),
            "Talheim, Example Region, Germany · 48.7710, 9.8820"
        );
        let bare = Hit {
            region: None,
            country: Some(String::new()),
            ..hit
        };
        assert_eq!(bare.label(), "Talheim · 48.7710, 9.8820");
    }

    #[tokio::test]
    async fn an_error_status_is_an_error() {
        let server = Server::start(vec![("/v1/search", Reply::status(500))]).await;
        search(&client(), server.base(), "Leipzig")
            .await
            .unwrap_err();
    }
}
