//! The request: one for all places, its parameters, its errors and the drop of a place without
//! a usable hour.

use super::*;
use crate::http::server::{Reply, Server};

#[test]
fn the_base_url_is_the_forecast_api() {
    assert_eq!(BASE_URL, "https://api.open-meteo.com");
}

#[tokio::test]
async fn fetch_asks_once_for_all_places_and_names_the_ids() {
    let server = Server::start(vec![("/v1/forecast", Reply::ok(LEIPZIG_LISBOA))]).await;
    let client = http::http_client(std::time::Duration::from_secs(5)).unwrap();
    let places = leipzig_and_lisboa();
    let fetched = fetch(&client, server.base(), &places, 12, 0).await.unwrap();
    let forecasts = &fetched.forecasts;
    assert!(fetched.dropped.is_empty());
    let ids: Vec<_> = forecasts.iter().map(|(id, _)| id.to_string()).collect();
    assert_eq!(ids, ["51.3400_12.3700", "38.7200_-9.1400"]);
    assert_eq!(forecasts[1].1.timezone, "Europe/Lisbon");
    let requests = server.requests();
    assert_eq!(requests.len(), 1);
    for part in [
        "latitude=51.34%2C38.72",
        "longitude=12.37%2C-9.14",
        "timezone=auto",
        "forecast_days=12",
        "precipitation_probability",
        "wind_gusts_10m%2Ccloud_cover%2Csnow_depth%2Cfreezing_level_height",
        "wind_gusts_10m%2Csnowfall",
        "wind_gusts_10m_max%2Csnowfall_sum%2Cuv_index_max%2Csunshine_duration",
    ] {
        assert!(requests[0].contains(part), "{part} in {}", requests[0]);
    }
    assert!(!requests[0].contains("pressure"));
    // The sun times come from `sky`, so the request asks for none.
    assert!(!requests[0].contains("sunrise"));
}

#[tokio::test]
async fn fetch_of_one_place_parses_the_object() {
    let server = Server::start(vec![("/v1/forecast", Reply::ok(LEIPZIG))]).await;
    let client = http::http_client(std::time::Duration::from_secs(5)).unwrap();
    let fetched = fetch(&client, server.base(), &[place(51.34, 12.37)], 12, 0)
        .await
        .unwrap();
    assert_eq!(fetched.forecasts.len(), 1);
    assert_twelve_full_days(&fetched.forecasts[0].1);
}

#[tokio::test]
async fn fetch_without_places_sends_no_request() {
    let server = Server::start(vec![]).await;
    let client = http::http_client(std::time::Duration::from_secs(5)).unwrap();
    assert!(
        fetch(&client, server.base(), &[], 12, 0)
            .await
            .unwrap()
            .forecasts
            .is_empty()
    );
    assert!(server.requests().is_empty());
}

#[tokio::test]
async fn fetch_with_a_wrong_number_of_forecasts_is_an_error() {
    let server = Server::start(vec![("/v1/forecast", Reply::ok(LEIPZIG))]).await;
    let client = http::http_client(std::time::Duration::from_secs(5)).unwrap();
    let error = fetch(&client, server.base(), &leipzig_and_lisboa(), 12, 0)
        .await
        .unwrap_err();
    assert!(format!("{error:#}").contains("1 forecasts for 2 places"));
}

#[tokio::test]
async fn fetch_reports_the_status_of_the_server() {
    let server = Server::start(vec![("/v1/forecast", Reply::status(429))]).await;
    let client = http::http_client(std::time::Duration::from_secs(5)).unwrap();
    let error = fetch(&client, server.base(), &[place(51.34, 12.37)], 12, 0)
        .await
        .unwrap_err();
    assert!(format!("{error:#}").contains("429"));
}

#[tokio::test]
async fn fetch_keeps_the_other_places_when_one_has_no_usable_hour() {
    let mut value: Value = serde_json::from_str(LEIPZIG_LISBOA).unwrap();
    let rows = value[1]["hourly"]["time"].as_array().map_or(0, Vec::len);
    for row in 0..rows {
        value[1]["hourly"]["temperature_2m"][row] = Value::Null;
    }
    let server = Server::start(vec![("/v1/forecast", Reply::ok(value.to_string()))]).await;
    let client = http::http_client(std::time::Duration::from_secs(5)).unwrap();
    let fetched = fetch(&client, server.base(), &leipzig_and_lisboa(), 12, 0)
        .await
        .unwrap();
    let ids: Vec<_> = fetched
        .forecasts
        .iter()
        .map(|(id, _)| id.to_string())
        .collect();
    assert_eq!(ids, ["51.3400_12.3700"]);
    assert_twelve_full_days(&fetched.forecasts[0].1);
    assert_eq!(fetched.dropped.len(), 1);
    assert_eq!(fetched.dropped[0].place, "38.7200, -9.1400");
    assert!(
        fetched.dropped[0]
            .reason
            .starts_with("no day with a usable hour is left"),
        "{}",
        fetched.dropped[0].reason
    );
}

#[tokio::test]
async fn fetch_of_a_single_place_without_a_usable_hour_drops_it() {
    let mut value: Value = serde_json::from_str(LEIPZIG).unwrap();
    let rows = value["hourly"]["time"].as_array().map_or(0, Vec::len);
    for row in 0..rows {
        value["hourly"]["temperature_2m"][row] = Value::Null;
    }
    let server = Server::start(vec![("/v1/forecast", Reply::ok(value.to_string()))]).await;
    let client = http::http_client(std::time::Duration::from_secs(5)).unwrap();
    let fetched = fetch(&client, server.base(), &[place(51.34, 12.37)], 12, 0)
        .await
        .unwrap();
    assert!(fetched.forecasts.is_empty());
    assert_eq!(fetched.dropped.len(), 1);
    assert!(
        fetched.dropped[0]
            .reason
            .contains("no day with a usable hour")
    );
}
