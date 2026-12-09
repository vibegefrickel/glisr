//! The fetch of the POIs against the test server with invented Overpass answers.

use std::time::Duration;

use serde_json::json;

use super::*;
use crate::http::server::{Reply, Server};

fn at(latitude: f64, longitude: f64) -> Coordinate {
    Coordinate {
        latitude,
        longitude,
    }
}

/// A track to the east along 50.9° north, from 10.30° to 10.34°.
fn track() -> Vec<Vec<Coordinate>> {
    vec![
        (0..5)
            .map(|index| at(50.9, 10.30 + f64::from(index) * 0.01))
            .collect(),
    ]
}

/// A bakery at km 2.1, a cemetery way at km 0.7, a pub, a node without a position, a far tap,
/// and a station at km 2.8.
fn answer() -> String {
    json!({
        "elements": [
            { "type": "node", "id": 11, "lat": 50.902, "lon": 10.33,
              "tags": { "shop": "bakery", "name": "Invented Bakery",
                        "opening_hours": "Mo-Sa 06:00-12:00" } },
            { "type": "way", "id": 22, "center": { "lat": 50.899, "lon": 10.31 },
              "nodes": [1, 2, 3], "tags": { "landuse": "cemetery" } },
            { "type": "node", "id": 33, "lat": 50.9, "lon": 10.32,
              "tags": { "amenity": "pub" } },
            { "type": "node", "id": 44, "tags": { "shop": "bakery" } },
            { "type": "node", "id": 55, "lat": 50.95, "lon": 10.32,
              "tags": { "man_made": "water_tap" } },
            { "type": "node", "id": 66, "lat": 50.9, "lon": 10.34,
              "tags": { "railway": "halt", "name": "Invented Halt" } }
        ]
    })
    .to_string()
}

#[tokio::test]
async fn the_fetch_asks_overpass_once_and_places_the_wanted_pois() {
    let server = Server::start(vec![("/overpass", Reply::ok(answer()))]).await;
    let interpreter = Interpreter::below(server.base());
    let fetched = fetch(&interpreter, track(), &PoisConfig::default(), None)
        .await
        .unwrap();
    assert_eq!(fetched.note, None);
    let ids: Vec<&str> = fetched.pois.iter().map(|poi| poi.osm_id.as_str()).collect();
    assert_eq!(ids, ["way/22", "node/11", "node/66"]);
    let bakery = &fetched.pois[1];
    assert_eq!(bakery.category, PoiCategory::Bakery);
    assert_eq!(bakery.name.as_deref(), Some("Invented Bakery"));
    assert_eq!(bakery.opening_hours.as_deref(), Some("Mo-Sa 06:00-12:00"));
    assert_eq!(bakery.off_m, 222);
    assert_eq!(fetched.pois[0].category, PoiCategory::Cemetery);
    assert_eq!(fetched.pois[0].name, None);
    let requests = server.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0], "/overpass");
    let bodies = server.bodies();
    assert!(bodies[0].starts_with("data=%5Bout%3Ajson%5D"), "{bodies:?}");
    assert!(server.heads()[0].starts_with("post /overpass "));
    assert!(server.heads()[0].contains("user-agent: glisr/"));
}

#[tokio::test]
async fn a_remark_of_overpass_ends_the_fetch_with_a_note() {
    let body = json!({
        "remark": "runtime error: Query timed out",
        "elements": [{ "type": "node", "id": 66, "lat": 50.9, "lon": 10.0005,
                       "tags": { "railway": "station" } }]
    });
    let server = Server::start(vec![("/overpass", Reply::ok(body.to_string()))]).await;
    let interpreter = Interpreter::below(server.base());
    // 200 km to the east, so the corridor of 2 km takes more than one query.
    let line = (0..280)
        .map(|step| at(50.9, 10.0 + f64::from(step) / 100.0))
        .collect();
    let fetched = fetch(&interpreter, vec![line], &PoisConfig::default(), None)
        .await
        .unwrap();
    assert!(fetched.pois.is_empty());
    assert_eq!(server.bodies().len(), 1);
    assert!(
        fetched.note.as_deref().unwrap().contains("Query timed out"),
        "{:?}",
        fetched.note
    );
}

#[tokio::test]
async fn a_busy_overpass_gets_one_more_request_per_wait_then_is_the_error() {
    let server = Server::start(vec![("/overpass", Reply::status(429))]).await;
    let interpreter = Interpreter {
        waits: vec![Duration::from_millis(1)],
        ..Interpreter::below(server.base())
    };
    let error = fetch(&interpreter, track(), &PoisConfig::default(), None)
        .await
        .unwrap_err();
    assert!(error.contains("Overpass does not answer"), "{error}");
    assert!(error.contains("429"), "{error}");
    assert_eq!(server.requests().len(), 2);
}

#[tokio::test]
async fn a_failed_interpreter_passes_the_query_to_the_next() {
    let server = Server::start(vec![
        ("/busy", Reply::status(502)),
        ("/html", Reply::ok("<html>runtime error</html>")),
        ("/broken", Reply::status(400)),
        ("/overpass", Reply::ok(answer())),
    ])
    .await;
    let base = server.base();
    let interpreter = Interpreter {
        urls: vec![
            format!("{base}/busy"),
            format!("{base}/html"),
            "http://127.0.0.1:9/down".to_owned(),
            format!("{base}/overpass"),
        ],
        waits: vec![Duration::from_millis(1)],
    };
    let fetched = fetch(&interpreter, track(), &PoisConfig::default(), None)
        .await
        .unwrap();
    assert_eq!(fetched.pois.len(), 3);
    assert_eq!(server.requests().len(), 3, "no wait after an answer");
    // A refused query fails on every interpreter, so the next one gets no request.
    let refused = Interpreter {
        urls: vec![format!("{base}/broken"), format!("{base}/overpass")],
        ..interpreter
    };
    let error = fetch(&refused, track(), &PoisConfig::default(), None)
        .await
        .unwrap_err();
    assert!(error.contains("400"), "{error}");
    assert_eq!(server.requests().len(), 4);
}

/// A mirror with access rules of its own answers 403. The query is not at fault, so the next
/// interpreter still gets it.
#[tokio::test]
async fn a_refusal_of_a_mirror_passes_the_query_to_the_next() {
    let server = Server::start(vec![
        ("/busy", Reply::status(504)),
        ("/forbidden", Reply::status(403)),
        ("/overpass", Reply::ok(answer())),
    ])
    .await;
    let base = server.base();
    let interpreter = Interpreter {
        urls: vec![
            format!("{base}/busy"),
            format!("{base}/forbidden"),
            format!("{base}/overpass"),
        ],
        waits: vec![Duration::from_millis(1)],
    };
    let fetched = fetch(&interpreter, track(), &PoisConfig::default(), None)
        .await
        .unwrap();
    assert_eq!(fetched.pois.len(), 3);
    assert_eq!(server.requests().len(), 3);
}

#[tokio::test]
async fn no_category_or_no_point_asks_nothing() {
    let server = Server::start(vec![("/overpass", Reply::ok(answer()))]).await;
    let interpreter = Interpreter::below(server.base());
    let none = PoisConfig {
        categories: Vec::new(),
        ..PoisConfig::default()
    };
    assert_eq!(
        fetch(&interpreter, track(), &none, None).await,
        Ok(Fetched::default())
    );
    let fetched = fetch(&interpreter, Vec::new(), &PoisConfig::default(), None).await;
    assert_eq!(fetched, Ok(Fetched::default()));
    assert!(server.requests().is_empty());
}

#[tokio::test]
async fn a_long_track_asks_several_queries_and_a_poi_of_two_answers_counts_once() {
    let body = json!({
        "elements": [{ "type": "node", "id": 66, "lat": 50.9, "lon": 10.0005,
                       "tags": { "railway": "station" } }]
    });
    let server = Server::start(vec![("/overpass", Reply::ok(body.to_string()))]).await;
    let interpreter = Interpreter::below(server.base());
    // 200 km to the east, so the corridor of 2 km takes more than one query.
    let line = (0..280)
        .map(|step| at(50.9, 10.0 + f64::from(step) / 100.0))
        .collect();
    let fetched = fetch(&interpreter, vec![line], &PoisConfig::default(), None)
        .await
        .unwrap();
    let ids: Vec<&str> = fetched.pois.iter().map(|poi| poi.osm_id.as_str()).collect();
    assert_eq!(ids, ["node/66"]);
    assert!(server.bodies().len() >= 2, "{}", server.bodies().len());
}

#[tokio::test]
async fn a_track_that_needs_too_many_queries_asks_nothing_and_is_the_error() {
    let server = Server::start(vec![("/overpass", Reply::ok(answer()))]).await;
    let interpreter = Interpreter::below(server.base());
    // 1400 km to the east, so the corridor of 2 km takes about 32 queries.
    let line = (0..2000)
        .map(|step| at(50.9, 10.0 + f64::from(step) / 100.0))
        .collect();
    let config = PoisConfig {
        corridor_m: 1000,
        ..PoisConfig::default()
    };
    let error = fetch(&interpreter, vec![line], &config, None)
        .await
        .unwrap_err();
    assert!(error.ends_with("more than 16."), "{error}");
    assert!(server.requests().is_empty());
}

/// A track that starts at the invented fountain and the bakery in the offline coverage and runs
/// south out of it.
fn leaving_track() -> Vec<Vec<Coordinate>> {
    vec![vec![at(50.2, 10.2), at(50.21, 10.21), at(49.5, 10.21)]]
}

fn ids(fetched: &Fetched) -> Vec<&str> {
    fetched.pois.iter().map(|poi| poi.osm_id.as_str()).collect()
}

#[tokio::test]
async fn a_track_inside_the_offline_coverage_asks_no_web_service() {
    let dir = tempfile::tempdir().unwrap();
    let source = crate::offline::testing::source(dir.path());
    let server = Server::start(Vec::new()).await;
    let interpreter = Interpreter::below(server.base());
    let track = vec![vec![at(50.2, 10.2), at(50.21, 10.21)]];
    let fetched = fetch(&interpreter, track, &PoisConfig::default(), Some(&source))
        .await
        .unwrap();
    assert_eq!(ids(&fetched), ["node/101", "node/102"]);
    assert_eq!(fetched.note, None);
    assert!(!fetched.web, "r needs no pause after it");
    assert!(server.bodies().is_empty());
}

#[tokio::test]
async fn the_part_outside_goes_to_overpass_and_its_pois_join_the_offline_pois() {
    let dir = tempfile::tempdir().unwrap();
    let source = crate::offline::testing::source(dir.path());
    let abroad = json!({ "elements": [
        { "type": "node", "id": 7, "lat": 49.8, "lon": 10.21, "tags": { "shop": "bakery" } }
    ] });
    let server = Server::start(vec![("/overpass", Reply::ok(abroad.to_string()))]).await;
    let interpreter = Interpreter::below(server.base());
    let fetched = fetch(
        &interpreter,
        leaving_track(),
        &PoisConfig::default(),
        Some(&source),
    )
    .await
    .unwrap();
    assert_eq!(ids(&fetched), ["node/101", "node/102", "node/7"]);
    assert!(fetched.web);
    assert_eq!(server.bodies().len(), 1);
}

#[tokio::test]
async fn offline_pois_and_too_many_queries_keep_the_pois_and_ask_no_web_service() {
    let dir = tempfile::tempdir().unwrap();
    let source = crate::offline::testing::source(dir.path());
    let server = Server::start(vec![("/overpass", Reply::ok(answer()))]).await;
    let interpreter = Interpreter::below(server.base());
    // From the offline coverage 1400 km to the east, so the rest takes about 32 queries.
    let mut line = vec![at(50.2, 10.2), at(50.21, 10.21)];
    line.extend((0..2000).map(|step| at(50.9, 10.3 + f64::from(step) / 100.0)));
    let config = PoisConfig {
        corridor_m: 1000,
        ..PoisConfig::default()
    };
    let fetched = fetch(&interpreter, vec![line], &config, Some(&source))
        .await
        .unwrap();
    assert!(!fetched.pois.is_empty());
    assert!(fetched.note.is_some());
    assert!(!fetched.web, "no request went out, so r needs no pause");
    assert!(server.requests().is_empty());
}

#[tokio::test]
async fn a_missing_offline_file_asks_overpass_for_the_whole_track() {
    let dir = tempfile::tempdir().unwrap();
    let paths = crate::paths::Paths::below(dir.path());
    let source = Source::new(&paths);
    let server = Server::start(vec![("/overpass", Reply::ok(answer()))]).await;
    let interpreter = Interpreter::below(server.base());
    let fetched = fetch(&interpreter, track(), &PoisConfig::default(), Some(&source))
        .await
        .unwrap();
    assert_eq!(fetched.pois.len(), 3);
    assert_eq!(server.bodies().len(), 1);
}

#[tokio::test]
async fn a_remark_or_an_error_for_the_part_outside_keeps_the_offline_pois_with_a_note() {
    let dir = tempfile::tempdir().unwrap();
    let source = crate::offline::testing::source(dir.path());
    let remark = json!({ "remark": "runtime error: Query timed out", "elements": [] });
    let server = Server::start(vec![("/overpass", Reply::ok(remark.to_string()))]).await;
    let interpreter = Interpreter::below(server.base());
    let fetched = fetch(
        &interpreter,
        leaving_track(),
        &PoisConfig::default(),
        Some(&source),
    )
    .await
    .unwrap();
    assert_eq!(ids(&fetched), ["node/101", "node/102"]);
    assert!(fetched.note.unwrap().contains("Query timed out"));

    let silent = Server::start(vec![("/overpass", Reply::status(429))]).await;
    let interpreter = Interpreter {
        waits: Vec::new(),
        ..Interpreter::below(silent.base())
    };
    let fetched = fetch(
        &interpreter,
        leaving_track(),
        &PoisConfig::default(),
        Some(&source),
    )
    .await
    .unwrap();
    assert_eq!(ids(&fetched), ["node/101", "node/102"]);
    assert!(fetched.note.unwrap().contains("Overpass does not answer"));
}

#[test]
fn the_order_of_all_categories_decides_also_with_a_config_subset() {
    // A named viewpoint on a peak with wikidata is a viewpoint, as in the offline file.
    let answer: Answer = serde_json::from_value(json!({
        "elements": [
            { "type": "node", "id": 77, "lat": 50.9, "lon": 10.32,
              "tags": { "tourism": "viewpoint", "name": "Invented Top",
                        "natural": "peak", "wikidata": "Q1" } }
        ]
    }))
    .unwrap();
    assert!(candidates(answer, &[PoiCategory::Peak]).is_empty());
}
