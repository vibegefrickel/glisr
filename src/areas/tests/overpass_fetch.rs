//! The fetch of Overpass: the doubles, the remark, the abroad parts and the joined errors.

use super::*;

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
    let fetched = fetch(&AreaSites::below(server.base()), lines, Vec::new(), None)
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
    assert_eq!(requests.len(), 3, "{requests:?}");
    assert_eq!(requests[2], "/overpass");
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
    let fetched = fetch(&AreaSites::below(server.base()), lines, Vec::new(), None)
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
    let error = fetch(&AreaSites::below(server.base()), lines, Vec::new(), None)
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
    let fetched = fetch(&AreaSites::below(server.base()), lines, Vec::new(), None)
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
    let error = fetch(&AreaSites::below(server.base()), lines, Vec::new(), None)
        .await
        .unwrap_err();
    assert!(error.contains("The BfN does not answer"), "{error}");
    assert!(error.contains(" · Overpass does not answer"), "{error}");
}

#[tokio::test]
async fn a_wide_track_asks_several_queries_and_an_area_of_two_answers_counts_once() {
    let server = Server::start(vec![(
        "/overpass",
        Reply::ok(
            json!({ "elements": [
                osm_way(&json!({ "leisure": "nature_reserve", "name": "Invented Marsh" }), -9.25, -9.15, 38.68),
            ]})
            .to_string(),
        ),
    )])
    .await;
    // A zigzag to the east, 0.005° apart, with a swing of 0.01° north, which needs a wide radius.
    let zigzag = (0..2000)
        .map(|index| {
            let north = if index % 2 == 0 { 0.0 } else { 0.01 };
            at(38.70 + north, -9.20 + f64::from(index) * 0.005)
        })
        .collect();
    let fetched = fetch(
        &AreaSites::below(server.base()),
        vec![zigzag],
        Vec::new(),
        None,
    )
    .await
    .unwrap();
    let (sections, _) = complete(&fetched);
    let names: Vec<&str> = sections
        .iter()
        .map(|section| section.name.as_str())
        .collect();
    assert_eq!(names, ["Invented Marsh"]);
    assert!(server.bodies().len() >= 2, "{}", server.bodies().len());
}
