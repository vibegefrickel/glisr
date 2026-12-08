//! The Overpass query for the protected areas and the read of its answer.

use serde_json::{Value, json};

use super::*;

fn answer(elements: &Value) -> Answer {
    serde_json::from_value(json!({ "elements": elements })).unwrap()
}

fn positions(points: &[(f64, f64)]) -> Value {
    Value::Array(
        points
            .iter()
            .map(|&(lon, lat)| json!({ "lat": lat, "lon": lon }))
            .collect(),
    )
}

const SQUARE: [(f64, f64); 5] = [
    (10.0, 50.0),
    (10.1, 50.0),
    (10.1, 50.1),
    (10.0, 50.1),
    (10.0, 50.0),
];

fn at(latitude: f64, longitude: f64) -> Coordinate {
    Coordinate {
        latitude,
        longitude,
    }
}

#[test]
fn the_query_asks_along_each_part_and_for_the_areas_that_hold_its_start() {
    assert_eq!(queries(&[]), Ok(Vec::new()));
    let morning = vec![at(50.0, 10.0), at(50.01, 10.01), at(50.0, 10.02)];
    let evening = vec![at(52.5, 13.4), at(52.51, 13.41)];
    let texts = queries(&[morning, evening]).unwrap();
    let first = "(around:5,50.00000,10.00000,50.01000,10.01000,50.00000,10.02000)";
    let second = "(around:5,52.50000,13.40000,52.51000,13.41000)";
    let boundary = "[~\"^(boundary|leisure)$\"~\"^(national_park|nature_reserve)$\"]";
    let reserve = "[\"boundary\"=\"protected_area\"][\"protect_class\"=\"2\"]";
    assert_eq!(
        texts,
        [format!(
            "[out:json][timeout:60];\
             (is_in(50.00000,10.00000);is_in(52.50000,13.40000);)->.holders;(\
             wr{boundary}(pivot.holders);wr{boundary}{first};wr{boundary}{second};\
             wr{reserve}(pivot.holders);wr{reserve}{first};wr{reserve}{second};\
             );out geom;"
        )]
    );
}

#[test]
fn many_parts_ask_at_most_eight_holders_spread_over_the_parts() {
    // 40 short parts, each 0.1° east of the one before.
    let parts: Vec<Vec<Coordinate>> = (0..40)
        .map(|index| {
            let west = 5.0 + f64::from(index) / 10.0;
            vec![at(45.0, west), at(45.01, west + 0.01)]
        })
        .collect();
    let texts = queries(&parts).unwrap();
    assert_eq!(texts.len(), 1);
    let text = &texts[0];
    assert_eq!(text.matches("is_in(").count(), HOLDERS);
    for index in [0, 5, 10, 35] {
        let start = corridor::positions(&parts[index][..1], ",", ",");
        assert!(
            text.contains(&format!("is_in({start});")),
            "{index}: {text}"
        );
    }
    assert!(!text.contains("is_in(45.00000,5.10000);"));
    assert!(corridor::encoded_len(text) <= QUERY_LIMIT);
}

#[test]
fn a_query_over_the_limit_is_the_error() {
    let parts = vec![vec![at(45.0, 5.0), at(45.01, 5.01)]];
    let error = queries_within(&parts, 100).unwrap_err();
    assert!(
        error.starts_with("The Overpass query of the 1 parts abroad takes"),
        "{error}"
    );
    assert!(error.ends_with("more than 100."), "{error}");
}

#[test]
fn a_long_part_simplifies_until_the_query_fits_and_the_radius_covers_it() {
    // A zigzag of 20 000 points to the east, 0.0005° apart, with a swing of 0.001° north.
    let zigzag: Vec<Coordinate> = (0..20_000)
        .map(|index| {
            let north = if index % 2 == 0 { 0.0 } else { 0.001 };
            at(45.0 + north, 5.0 + f64::from(index) * 0.0005)
        })
        .collect();
    let texts = queries(&[zigzag]).unwrap();
    assert_eq!(texts.len(), 1);
    let text = &texts[0];
    assert!(corridor::encoded_len(text) <= QUERY_LIMIT);
    assert!(text.starts_with("[out:json][timeout:60];(is_in(45.00000,5.00000);)->.holders;"));
    assert_eq!(text.matches("(around:").count(), 2);
    // The zigzag swings 111 m, so the radius covers about 111 m.
    let radius: u32 = text
        .split("(around:")
        .nth(1)
        .and_then(|rest| rest.split(',').next())
        .unwrap()
        .parse()
        .unwrap();
    assert!((110..130).contains(&radius), "{radius}");
}

/// A zigzag of `count` points to the east, 0.005° apart, with a swing of 0.01° (1.1 km)
/// north. A simplification that drops a point leaves a point of the track 500 m or more away.
fn wide_zigzag(count: u32) -> Vec<Coordinate> {
    (0..count)
        .map(|index| {
            let north = if index % 2 == 0 { 0.0 } else { 0.01 };
            at(45.0 + north, 5.0 + f64::from(index) * 0.005)
        })
        .collect()
}

#[test]
fn a_wide_track_splits_into_queries_that_each_ask_for_the_holder_of_their_start() {
    let texts = queries(&[wide_zigzag(2000)]).unwrap();
    assert!((2..=MOST_QUERIES).contains(&texts.len()), "{}", texts.len());
    assert!(texts[0].contains("is_in(45.00000,5.00000);"));
    for text in &texts {
        assert!(corridor::encoded_len(text) <= QUERY_LIMIT);
        assert_eq!(text.matches("is_in(").count(), 1);
    }
    assert_ne!(texts[0], texts[1]);
}

#[test]
fn a_track_that_needs_too_many_queries_is_the_error() {
    let error = queries_within(&[wide_zigzag(1000)], 2000).unwrap_err();
    assert!(error.starts_with("The track abroad needs"), "{error}");
    assert!(
        error.ends_with(&format!("more than {MOST_QUERIES}.")),
        "{error}"
    );
}

#[test]
fn a_closed_way_gives_an_area_of_its_class() {
    let areas = parse(answer(&json!([
        { "type": "way", "id": 11, "tags": { "leisure": "nature_reserve", "name": "Invented Marsh" }, "geometry": positions(&SQUARE) },
        { "type": "way", "id": 12, "tags": { "boundary": "national_park" }, "geometry": positions(&SQUARE) },
        { "type": "way", "tags": { "boundary": "protected_area", "protect_class": "2" }, "geometry": positions(&SQUARE) },
    ])));
    let classes: Vec<AreaClass> = areas.iter().map(|area| area.class).collect();
    assert_eq!(
        classes,
        [
            AreaClass::NatureReserve,
            AreaClass::NationalPark,
            AreaClass::NationalPark
        ]
    );
    assert_eq!(areas[0].name, "Invented Marsh");
    assert_eq!(areas[1].name, "unnamed area");
    assert_eq!(areas[0].source, AreaSource::Osm);
    let ids: Vec<&str> = areas.iter().map(|area| area.id.as_str()).collect();
    assert_eq!(ids, ["way/11", "way/12", "way/0"]);
}

#[test]
fn another_protected_area_an_open_way_and_a_node_drop() {
    let open = &SQUARE[..3];
    let areas = parse(answer(&json!([
        { "type": "way", "tags": { "boundary": "protected_area", "protect_class": "5" }, "geometry": positions(&SQUARE) },
        { "type": "way", "tags": { "leisure": "nature_reserve" }, "geometry": positions(open) },
        { "type": "node", "tags": { "leisure": "nature_reserve" } },
        { "type": "way", "tags": { "highway": "path" }, "geometry": positions(&SQUARE) },
    ])));
    assert!(areas.is_empty());
}

#[test]
fn a_relation_joins_its_outer_ways_and_keeps_its_hole() {
    let north = [(10.0, 50.0), (10.1, 50.0), (10.1, 50.1)];
    // The second way runs backwards, so the join turns it round.
    let south = [(10.0, 50.0), (10.0, 50.1), (10.1, 50.1)];
    let hole = [
        (10.04, 50.04),
        (10.06, 50.04),
        (10.06, 50.06),
        (10.04, 50.04),
    ];
    let areas = parse(answer(&json!([{
        "type": "relation",
        "tags": { "leisure": "nature_reserve", "name": "Invented Forest" },
        "members": [
            { "type": "way", "role": "outer", "geometry": positions(&north) },
            { "type": "way", "role": "outer", "geometry": positions(&south) },
            { "type": "way", "role": "inner", "geometry": positions(&hole) },
            { "type": "node", "role": "label" },
        ]
    }])));
    assert_eq!(areas.len(), 1);
    let polygon = &areas[0].shape.0[0];
    assert_eq!(polygon.exterior().0.len(), 5);
    assert_eq!(polygon.interiors().len(), 1);
    assert!(!areas[0].shape.intersects(&Point::new(10.05, 50.045)));
    assert!(areas[0].shape.intersects(&Point::new(10.08, 50.08)));
}

#[test]
fn each_tag_of_the_osmium_filter_is_in_the_overpass_filters() {
    for (key, value) in TAGS {
        assert!(
            FILTERS
                .iter()
                .any(|filter| filter.contains(key) && filter.contains(value)),
            "{key}={value}"
        );
    }
    let tags = |pairs: &[(&str, &str)]| -> HashMap<String, String> {
        pairs
            .iter()
            .map(|&(key, value)| (key.to_owned(), value.to_owned()))
            .collect()
    };
    assert_eq!(
        class(&tags(&[("boundary", "protected_area")])),
        None,
        "an area without the class 2 is no national park"
    );
}
