use serde_json::{Value, json};

use super::*;
use crate::{
    http::server::{Reply, Server},
    model::{AreaClass, AreaSource},
};

fn at(latitude: f64, longitude: f64) -> Coordinate {
    Coordinate {
        latitude,
        longitude,
    }
}

/// A track to the east at 50.075° north from 10.0° to 10.15°, in Thuringia, far from a border.
fn in_germany() -> Vec<Vec<Coordinate>> {
    vec![
        (0..=30)
            .map(|step| at(50.075, 10.0 + f64::from(step) / 200.0))
            .collect(),
    ]
}

/// A track from Bad Schandau past Hřensko into the Czech part of the Sächsische Schweiz.
fn into_czechia() -> Vec<Vec<Coordinate>> {
    vec![
        (0..=30)
            .map(|step| {
                let step = f64::from(step);
                at(50.917 - step * 0.0022, 14.153 + step * 0.0049)
            })
            .collect(),
    ]
}

fn bounds_of(lines: &[Vec<Coordinate>]) -> (Coordinate, Coordinate) {
    let points = lines.iter().flatten();
    let south = points
        .clone()
        .map(|point| point.latitude)
        .fold(90.0, f64::min);
    let north = points
        .clone()
        .map(|point| point.latitude)
        .fold(-90.0, f64::max);
    let west = points
        .clone()
        .map(|point| point.longitude)
        .fold(180.0, f64::min);
    let east = points.map(|point| point.longitude).fold(-180.0, f64::max);
    (at(south - 0.01, west), at(north + 0.01, east))
}

/// The corners of the box from `west` to `east` and from `south` to `south` + 0.05°.
fn corners(west: f64, east: f64, south: f64) -> [(f64, f64); 5] {
    let north = south + 0.05;
    [
        (west, south),
        (east, south),
        (east, north),
        (west, north),
        (west, south),
    ]
}

/// A feature of the BfN with a multipolygon in longitude, latitude.
fn feature(name: &str, west: f64, east: f64, south: f64) -> Value {
    let ring: Vec<[f64; 2]> = corners(west, east, south)
        .iter()
        .map(|&(lon, lat)| [lon, lat])
        .collect();
    json!({
        "type": "Feature",
        "properties": { "GmlID": "Naturschutzgebiete.1", "OBJECTID": 1, "NAME": name, "BFN_ID": "NSG01" },
        "geometry": { "type": "MultiPolygon", "coordinates": [[ring]] }
    })
}

/// A GeoJSON answer of the WFS, as the BfN sends it.
fn wfs(features: &[Value]) -> String {
    json!({
        "type": "FeatureCollection",
        "crs": { "type": "name", "properties": { "name": "EPSG:4326" } },
        "features": features
    })
    .to_string()
}

fn osm_way(tags: &Value, west: f64, east: f64, south: f64) -> Value {
    let geometry: Vec<Value> = corners(west, east, south)
        .iter()
        .map(|&(lon, lat)| json!({ "lat": lat, "lon": lon }))
        .collect();
    json!({ "type": "way", "tags": tags, "geometry": geometry })
}

fn route(layer: &str) -> String {
    format!("TYPENAMES=schutzgebiet%3A{layer}")
}

/// The sections and the note of a complete result.
fn complete(fetched: Fetched) -> (Vec<AreaSection>, Option<String>) {
    match fetched {
        Fetched::Complete { sections, note } => (sections, note),
        Fetched::Partial(note) => panic!("a partial result: {note}"),
    }
}

/// The note of a partial result.
fn partial(fetched: Fetched) -> String {
    match fetched {
        Fetched::Partial(note) => note,
        Fetched::Complete { sections, .. } => panic!("a complete result: {sections:?}"),
    }
}

#[tokio::test]
async fn a_track_in_germany_asks_only_the_bfn_and_names_a_full_layer() {
    let many: Vec<Value> = (0..1000)
        .map(|index| feature("Far Heath", 6.0, 6.001, 47.0 + f64::from(index) / 1000.0))
        .collect();
    let server = Server::start(vec![
        (
            route("Naturschutzgebiete").as_str(),
            Reply::ok(wfs(&[feature("Invented Moor", 10.05, 10.1, 50.05)])),
        ),
        (
            route("Landschaftsschutzgebiete").as_str(),
            Reply::ok(wfs(&many)),
        ),
        ("/wfs", Reply::ok(wfs(&[]))),
    ])
    .await;
    let lines = in_germany();
    let bounds = bounds_of(&lines);
    let fetched = fetch(&AreaSites::below(server.base()), lines, bounds)
        .await
        .unwrap();
    let (sections, note) = complete(fetched);
    let names: Vec<&str> = sections
        .iter()
        .map(|section| section.name.as_str())
        .collect();
    assert_eq!(names, ["Invented Moor"]);
    assert_eq!(sections[0].class, AreaClass::Naturschutzgebiet);
    assert_eq!(sections[0].area_id, "NSG01");
    let note = note.unwrap();
    assert!(
        note.contains("The BfN layer Landschaftsschutzgebiete has 1000 areas or more here"),
        "{note}"
    );
    let requests = server.requests();
    assert_eq!(requests.len(), 8, "{requests:?}");
    assert!(requests.iter().all(|request| request.starts_with("/wfs?")));
    assert!(requests[0].starts_with("/wfs?SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&"));
    assert!(requests[0].contains("OUTPUTFORMAT=GEOJSON"));
    assert!(requests[0].contains("SRSNAME=urn%3Aogc%3Adef%3Acrs%3AEPSG%3A%3A4326"));
}

#[tokio::test]
async fn a_layer_that_fails_gives_a_partial_result_that_names_it() {
    let server = Server::start(vec![
        (
            route("Naturschutzgebiete").as_str(),
            Reply::ok(wfs(&[feature("Invented Moor", 10.05, 10.1, 50.05)])),
        ),
        (route("Vogelschutzgebiete").as_str(), Reply::status(500)),
        ("/wfs", Reply::ok(wfs(&[]))),
    ])
    .await;
    let lines = in_germany();
    let bounds = bounds_of(&lines);
    let fetched = fetch(&AreaSites::below(server.base()), lines, bounds)
        .await
        .unwrap();
    let note = partial(fetched);
    assert_eq!(
        note,
        "The BfN layer Vogelschutzgebiete does not answer. The stored areas stay."
    );
}

#[tokio::test]
async fn a_track_into_czechia_also_asks_overpass_and_drops_the_doubles() {
    let server = Server::start(vec![
        (
            route("Nationalparke").as_str(),
            Reply::ok(wfs(&[feature("Invented Park", 14.15, 14.19, 50.88)])),
        ),
        ("/wfs", Reply::ok(wfs(&[]))),
        (
            "/overpass",
            Reply::ok(
                json!({ "elements": [
                    osm_way(&json!({ "boundary": "national_park", "name": "Park (OSM)" }), 14.15, 14.19, 50.88),
                    osm_way(&json!({ "boundary": "national_park", "name": "Invented Czech Park" }), 14.26, 14.30, 50.84),
                ]})
                .to_string(),
            ),
        ),
    ])
    .await;
    let lines = into_czechia();
    let bounds = bounds_of(&lines);
    let fetched = fetch(&AreaSites::below(server.base()), lines, bounds)
        .await
        .unwrap();
    let (sections, note) = complete(fetched);
    let found: Vec<(AreaSource, &str)> = sections
        .iter()
        .map(|section| (section.source, section.name.as_str()))
        .collect();
    assert_eq!(
        found,
        [
            (AreaSource::Bfn, "Invented Park"),
            (AreaSource::Osm, "Invented Czech Park")
        ]
    );
    assert_eq!(note, None);
    let requests = server.requests();
    assert_eq!(requests.len(), 9, "{requests:?}");
    assert_eq!(requests[8], "/overpass");
    let bodies = server.bodies();
    assert_eq!(bodies.len(), 1);
    assert!(bodies[0].starts_with("data=%5Bout%3Ajson%5D"), "{bodies:?}");
}

#[tokio::test]
async fn a_remark_of_overpass_gives_a_partial_result() {
    let server = Server::start(vec![(
        "/overpass",
        Reply::ok(
            json!({
                "elements": [osm_way(&json!({ "boundary": "national_park" }), -9.25, -9.15, 38.68)],
                "remark": "runtime error: Query timed out"
            })
            .to_string(),
        ),
    )])
    .await;
    let lines = vec![vec![at(38.70, -9.20), at(38.71, -9.19)]];
    let bounds = bounds_of(&lines);
    let fetched = fetch(&AreaSites::below(server.base()), lines, bounds)
        .await
        .unwrap();
    assert_eq!(
        partial(fetched),
        "Overpass stopped early, so OSM areas can be missing: runtime error: Query timed out. The stored areas stay."
    );
}

#[tokio::test]
async fn a_track_abroad_asks_only_overpass_and_its_error_is_the_result() {
    let server = Server::start(vec![("/overpass", Reply::status(429))]).await;
    let lines = vec![vec![at(38.70, -9.20), at(38.71, -9.19)]];
    let bounds = bounds_of(&lines);
    let error = fetch(&AreaSites::below(server.base()), lines, bounds)
        .await
        .unwrap_err();
    assert!(error.starts_with("Overpass does not answer"), "{error}");
    assert!(error.contains("429"), "{error}");
    assert_eq!(server.requests().len(), 1);
}

#[tokio::test]
async fn without_overpass_the_result_is_partial() {
    let server = Server::start(vec![
        (
            route("Nationalparke").as_str(),
            Reply::ok(wfs(&[feature("Invented Park", 14.15, 14.19, 50.88)])),
        ),
        ("/wfs", Reply::ok(wfs(&[]))),
        ("/overpass", Reply::status(504)),
    ])
    .await;
    let lines = into_czechia();
    let bounds = bounds_of(&lines);
    let fetched = fetch(&AreaSites::below(server.base()), lines, bounds)
        .await
        .unwrap();
    let note = partial(fetched);
    assert!(note.starts_with("Overpass does not answer"), "{note}");
    assert!(
        note.ends_with("504 Gateway Timeout. The stored areas stay."),
        "{note}"
    );
}

#[tokio::test]
async fn when_both_services_fail_the_errors_join() {
    let server = Server::start(vec![]).await;
    let lines = into_czechia();
    let bounds = bounds_of(&lines);
    let error = fetch(&AreaSites::below(server.base()), lines, bounds)
        .await
        .unwrap_err();
    assert!(error.contains("The BfN does not answer"), "{error}");
    assert!(error.contains(" · Overpass does not answer"), "{error}");
}

#[test]
fn the_default_sites_are_the_real_services() {
    let sites = AreaSites::default();
    assert!(sites.bfn.starts_with("https://geodienste.bfn.de/"));
    assert!(sites.overpass.url.starts_with("https://overpass-api.de/"));
    assert_eq!(sites.overpass.waits.len(), 2);
}
