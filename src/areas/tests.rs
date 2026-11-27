use serde_json::{Value, json};

use super::*;
use crate::{
    http::server::{Reply, Server},
    model::AreaClass,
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

/// The sections that a complete result writes into an empty store, and its note.
fn complete(fetched: &Fetched) -> (Vec<AreaSection>, Option<String>) {
    assert!(!fetched.failed(), "a partial result: {fetched:?}");
    let sections = fetched
        .writes(&[])
        .into_iter()
        .inspect(|write| assert!(write.mark))
        .flat_map(|write| write.sections)
        .collect();
    (sections, fetched.note())
}

/// The note of a partial result.
fn partial(fetched: &Fetched) -> String {
    assert!(fetched.failed(), "a complete result: {fetched:?}");
    fetched.note().unwrap()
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
    let fetched = fetch(&AreaSites::below(server.base()), lines, Vec::new())
        .await
        .unwrap();
    let (sections, note) = complete(&fetched);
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
    let fetched = fetch(&AreaSites::below(server.base()), lines, Vec::new())
        .await
        .unwrap();
    let note = partial(&fetched);
    assert_eq!(
        note,
        "The BfN layer Vogelschutzgebiete does not answer. The stored areas stay."
    );
    // The failed request gets one retry, and the other layers one request each.
    let requests = server.requests();
    let failed = requests
        .iter()
        .filter(|request| request.contains(&route("Vogelschutzgebiete")))
        .count();
    assert_eq!((failed, requests.len()), (2, 9));
}

#[tokio::test]
async fn a_refused_request_and_an_answer_that_does_not_parse_get_no_retry() {
    let server = Server::start(vec![
        (route("Vogelschutzgebiete").as_str(), Reply::status(400)),
        (route("Naturparke").as_str(), Reply::ok("not json")),
        (route("Nationalparke").as_str(), Reply::status(429)),
        ("/wfs", Reply::ok(wfs(&[]))),
    ])
    .await;
    let fetched = fetch(&AreaSites::below(server.base()), in_germany(), Vec::new())
        .await
        .unwrap();
    let note = partial(&fetched);
    assert!(
        note.contains("The BfN layer Vogelschutzgebiete does not answer."),
        "{note}"
    );
    assert!(
        note.contains("The BfN layer Naturparke does not answer."),
        "{note}"
    );
    let requests = server.requests();
    let count = |layer: &str| {
        requests
            .iter()
            .filter(|request| request.contains(&route(layer)))
            .count()
    };
    // 400 and a bad answer end the layer at once, 429 gets one retry.
    assert_eq!(
        (
            count("Vogelschutzgebiete"),
            count("Naturparke"),
            count("Nationalparke")
        ),
        (1, 1, 2)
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
    let fetched = fetch(&AreaSites::below(server.base()), lines, Vec::new())
        .await
        .unwrap();
    let (sections, note) = complete(&fetched);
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
    let fetched = fetch(&AreaSites::below(server.base()), lines, Vec::new())
        .await
        .unwrap();
    assert_eq!(
        partial(&fetched),
        "Overpass stopped early, so OSM areas can be missing: runtime error: Query timed out. The stored areas stay."
    );
}

#[tokio::test]
async fn a_track_abroad_asks_only_overpass_and_its_error_is_the_result() {
    let server = Server::start(vec![("/overpass", Reply::status(429))]).await;
    let lines = vec![vec![at(38.70, -9.20), at(38.71, -9.19)]];
    let error = fetch(&AreaSites::below(server.base()), lines, Vec::new())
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
    let fetched = fetch(&AreaSites::below(server.base()), lines, Vec::new())
        .await
        .unwrap();
    let note = partial(&fetched);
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
    let error = fetch(&AreaSites::below(server.base()), lines, Vec::new())
        .await
        .unwrap_err();
    assert!(error.contains("The BfN does not answer"), "{error}");
    assert!(error.contains(" · Overpass does not answer"), "{error}");
}

#[test]
fn the_default_sites_are_the_real_services() {
    let sites = AreaSites::default();
    assert!(sites.bfn.starts_with("https://geodienste.bfn.de/"));
    assert_eq!(sites.bfn_retry, bfn::RETRY_WAIT);
    assert!(sites.overpass.url.starts_with("https://overpass-api.de/"));
    assert_eq!(sites.overpass.waits.len(), 2);
}

#[tokio::test]
async fn a_long_track_asks_each_layer_once_per_filter_and_an_area_of_two_answers_stays_once() {
    let server = Server::start(vec![(
        "/wfs",
        Reply::ok(wfs(&[feature("Invented Moor", 10.05, 10.1, 50.05)])),
    )])
    .await;
    // A zigzag of 1500 points to the east from 10.0° to 11.5°, 0.001° apart, with a swing of
    // 0.01°, in Thuringia.
    let lines = vec![
        (0..1500)
            .map(|index| {
                let north = if index % 2 == 0 { 0.0 } else { 0.01 };
                at(50.075 + north, 10.0 + f64::from(index) / 1000.0)
            })
            .collect(),
    ];
    let fetched = fetch(&AreaSites::below(server.base()), lines, Vec::new())
        .await
        .unwrap();
    let (sections, note) = complete(&fetched);
    let names: Vec<&str> = sections
        .iter()
        .map(|section| section.name.as_str())
        .collect();
    // Each layer gives the moor in each answer, and the drop by the id keeps one per layer.
    assert_eq!(names, ["Invented Moor"; 8]);
    assert_eq!(note, None);
    let requests = server.requests();
    assert!(requests.len() > 8 * 3, "{}", requests.len());
    assert_eq!(requests.len() % 8, 0);
    assert!(
        requests
            .iter()
            .all(|request| request.contains("&FILTER=%3Cfes%3AFilter") && !request.contains("BBOX"))
    );
}

#[tokio::test]
async fn a_track_from_abroad_asks_the_bfn_only_near_germany_and_overpass_only_abroad() {
    let server = Server::start(vec![
        ("/wfs", Reply::ok(wfs(&[]))),
        (
            "/overpass",
            Reply::ok(json!({ "elements": [] }).to_string()),
        ),
    ])
    .await;
    // From Lisbon to Madrid, then into the Sächsische Schweiz and on to Thuringia.
    let mut line = vec![at(38.7, -9.2), at(40.4, -3.7)];
    line.extend(into_czechia()[0].iter().rev());
    line.extend(in_germany()[0].iter());
    let fetched = fetch(&AreaSites::below(server.base()), vec![line], Vec::new())
        .await
        .unwrap();
    assert_eq!(complete(&fetched), (Vec::new(), None));
    let requests = server.requests();
    assert_eq!(requests.len(), 9, "{requests:?}");
    // The BfN gets the track from Madrid on, and nothing of Lisbon.
    assert!(
        requests[0].contains("%3Cgml%3AposList%3E40.40000+-3.70000+"),
        "{}",
        requests[0]
    );
    assert!(!requests[0].contains("38.70000"));
    let bodies = server.bodies();
    assert!(
        bodies[0].contains("is_in%2838.70000%2C-9.20000%29"),
        "{}",
        bodies[0]
    );
    assert!(!bodies[0].contains("10.15000"), "{}", bodies[0]);
}

/// A section of `source` from `from_m` to `to_m`.
fn section(source: AreaSource, name: &str, (from_m, to_m): (u32, u32)) -> AreaSection {
    AreaSection {
        source,
        class: AreaClass::Naturschutzgebiet,
        name: name.to_owned(),
        area_id: name.to_owned(),
        from_m,
        to_m,
    }
}

fn complete_with(sections: Vec<AreaSection>) -> Outcome {
    Outcome::Complete {
        sections,
        note: None,
    }
}

#[test]
fn a_new_osm_result_drops_against_the_stored_bfn_sections() {
    let moor = section(AreaSource::Bfn, "Moor", (100, 900));
    let same = section(AreaSource::Osm, "Moor (OSM)", (120, 880));
    let marsh = section(AreaSource::Osm, "Marsh", (2000, 2500));
    let fetched = Fetched {
        bfn: None,
        osm: Some(complete_with(vec![same, marsh.clone()])),
    };
    assert_eq!(
        fetched.writes(std::slice::from_ref(&moor)),
        [AreaWrite {
            source: AreaSource::Osm,
            sections: vec![marsh],
            mark: true,
        }]
    );
    assert!(!fetched.failed());
    assert_eq!(fetched.note(), None);
}

#[test]
fn a_new_bfn_result_drops_the_stored_osm_sections_that_it_covers_without_an_osm_mark() {
    let moor = section(AreaSource::Bfn, "Moor", (100, 900));
    let same = section(AreaSource::Osm, "Moor (OSM)", (120, 880));
    let marsh = section(AreaSource::Osm, "Marsh", (2000, 2500));
    let failed = Some(Outcome::Failed("Overpass does not answer.".to_owned()));
    let fetched = Fetched {
        bfn: Some(complete_with(vec![moor.clone()])),
        osm: failed,
    };
    assert_eq!(
        fetched.writes(&[same.clone(), marsh.clone()]),
        [
            AreaWrite {
                source: AreaSource::Bfn,
                sections: vec![moor.clone()],
                mark: true,
            },
            AreaWrite {
                source: AreaSource::Osm,
                sections: vec![marsh.clone()],
                mark: false,
            }
        ]
    );
    // Without a covered OSM section, the OSM rows stay as they are.
    assert_eq!(fetched.writes(std::slice::from_ref(&marsh)).len(), 1);
    assert!(fetched.failed());
    // A failed BfN writes nothing for the BfN.
    let only_osm = Fetched {
        bfn: Some(Outcome::Failed(
            "The BfN layer Naturparke does not answer.".to_owned(),
        )),
        osm: Some(complete_with(Vec::new())),
    };
    let writes = only_osm.writes(&[moor, same]);
    assert_eq!(
        writes,
        [AreaWrite {
            source: AreaSource::Osm,
            sections: Vec::new(),
            mark: true,
        }]
    );
    assert_eq!(Fetched::default().writes(&[marsh]), []);
}

#[test]
fn the_note_names_the_failed_sources_first_and_then_the_full_layers() {
    let fetched = Fetched {
        bfn: Some(Outcome::Complete {
            sections: Vec::new(),
            note: Some("The BfN layer Naturparke has 1000 areas or more here.".to_owned()),
        }),
        osm: Some(Outcome::Failed("Overpass does not answer: 502.".to_owned())),
    };
    assert_eq!(
        fetched.note().unwrap(),
        "Overpass does not answer: 502. The stored areas stay. \
         The BfN layer Naturparke has 1000 areas or more here."
    );
}

#[tokio::test]
async fn a_marked_source_is_not_asked() {
    let server = Server::start(vec![
        ("/wfs", Reply::ok(wfs(&[]))),
        (
            "/overpass",
            Reply::ok(json!({ "elements": [] }).to_string()),
        ),
    ])
    .await;
    let sites = AreaSites::below(server.base());
    let fetched = fetch(&sites, into_czechia(), vec![AreaSource::Bfn])
        .await
        .unwrap();
    assert_eq!(fetched.bfn, None);
    assert_eq!(fetched.osm, Some(complete_with(Vec::new())));
    assert_eq!(server.requests(), ["/overpass"]);
    let none = fetch(&sites, into_czechia(), AreaSource::ALL.to_vec())
        .await
        .unwrap();
    assert_eq!(none, Fetched::default());
    // A track in Germany does not need Overpass: OSM completes without a request.
    let inland = fetch(&sites, in_germany(), vec![AreaSource::Bfn])
        .await
        .unwrap();
    assert_eq!(inland.osm, Some(complete_with(Vec::new())));
    assert_eq!(server.requests().len(), 1);
}

#[test]
fn a_refused_source_fails_with_its_cause_and_no_section() {
    let cause = "The Overpass query of the 3 parts abroad takes 40000 bytes, more than 32768.";
    assert_eq!(
        outcome(&in_germany(), Answer::refused(cause.to_owned())),
        Outcome::Failed(cause.to_owned())
    );
}
