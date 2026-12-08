//! The fetch of the BfN layers: the filters, the failures, the retry and the border.

use super::*;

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
        (route("Nationalparke").as_str(), Reply::ok(wfs(&many))),
        ("/wfs", Reply::ok(wfs(&[]))),
    ])
    .await;
    let lines = in_germany();
    let fetched = fetch(&AreaSites::below(server.base()), lines, Vec::new(), None)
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
        note.contains("The BfN layer Nationalparke has 1000 areas or more here"),
        "{note}"
    );
    let requests = server.requests();
    assert_eq!(requests.len(), 2, "{requests:?}");
    assert!(requests.iter().all(|request| request.starts_with("/wfs?")));
    assert!(requests[0].starts_with("/wfs?SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&"));
    assert!(requests[0].contains("OUTPUTFORMAT=GEOJSON"));
    assert!(requests[0].contains("SRSNAME=urn%3Aogc%3Adef%3Acrs%3AEPSG%3A%3A4326"));
}

#[tokio::test]
async fn a_layer_that_fails_its_retry_ends_the_fetch_as_a_service_that_does_not_answer() {
    for status in [500, 429] {
        let server = Server::start(vec![
            (
                route("Naturschutzgebiete").as_str(),
                Reply::ok(wfs(&[feature("Invented Moor", 10.05, 10.1, 50.05)])),
            ),
            (route("Nationalparke").as_str(), Reply::status(status)),
            ("/wfs", Reply::ok(wfs(&[]))),
        ])
        .await;
        let error = fetch(
            &AreaSites::below(server.base()),
            in_germany(),
            Vec::new(),
            None,
        )
        .await
        .unwrap_err();
        assert!(error.starts_with("The BfN does not answer"), "{error}");
        assert!(error.contains("Nationalparke"), "{error}");
        // The failed request of the first layer gets one retry, and the layer after it gets no
        // request.
        let requests = server.requests();
        let failed = requests
            .iter()
            .filter(|request| request.contains(&route("Nationalparke")))
            .count();
        assert_eq!((failed, requests.len()), (2, 2), "{status}");
    }
}

#[tokio::test]
async fn a_refused_request_and_an_answer_that_does_not_parse_get_no_retry() {
    for (failing, reply) in [
        ("Nationalparke", Reply::status(400)),
        ("Naturschutzgebiete", Reply::ok("not json")),
    ] {
        let server = Server::start(vec![
            (route(failing).as_str(), reply),
            ("/wfs", Reply::ok(wfs(&[]))),
        ])
        .await;
        let fetched = fetch(
            &AreaSites::below(server.base()),
            in_germany(),
            Vec::new(),
            None,
        )
        .await
        .unwrap();
        let note = partial(&fetched);
        assert!(
            note.contains(&format!("The BfN layer {failing} does not answer.")),
            "{note}"
        );
        let requests = server.requests();
        let failed = requests
            .iter()
            .filter(|request| request.contains(&route(failing)))
            .count();
        // 400 and a bad answer end the layer at once, and the other layer still goes out.
        assert_eq!((failed, requests.len()), (1, 2), "{failing}");
    }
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
    let fetched = fetch(&AreaSites::below(server.base()), lines, Vec::new(), None)
        .await
        .unwrap();
    let (sections, note) = complete(&fetched);
    let names: Vec<&str> = sections
        .iter()
        .map(|section| section.name.as_str())
        .collect();
    // Each layer gives the moor in each answer, and the drop by the id keeps one per layer.
    assert_eq!(names, ["Invented Moor"; 2]);
    assert_eq!(note, None);
    let requests = server.requests();
    assert!(requests.len() > 2 * 3, "{}", requests.len());
    assert_eq!(requests.len() % 2, 0);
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
    let fetched = fetch(
        &AreaSites::below(server.base()),
        vec![line],
        Vec::new(),
        None,
    )
    .await
    .unwrap();
    assert_eq!(complete(&fetched), (Vec::new(), None));
    let requests = server.requests();
    assert_eq!(requests.len(), 3, "{requests:?}");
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

#[tokio::test]
async fn a_cut_answer_of_a_layer_is_a_network_failure_with_one_retry() {
    let server = Server::start(vec![
        (
            route("Naturschutzgebiete").as_str(),
            Reply::ok(wfs(&[feature("Invented Moor", 10.05, 10.1, 50.05)])).cut_after(20),
        ),
        ("/wfs", Reply::ok(wfs(&[]))),
    ])
    .await;
    let error = fetch(
        &AreaSites::below(server.base()),
        in_germany(),
        Vec::new(),
        None,
    )
    .await
    .unwrap_err();
    assert!(error.contains("Naturschutzgebiete"), "{error}");
    let requests = server.requests();
    let cut = requests
        .iter()
        .filter(|request| request.contains(&route("Naturschutzgebiete")))
        .count();
    assert_eq!((cut, requests.len()), (2, 3));
}
