//! The parse of invented GeoJSON, the box of Germany and the URLs of the filters.

use serde_json::json;

use super::*;

fn collection(features: &Value) -> Collection {
    serde_json::from_value(json!({
        "type": "FeatureCollection",
        "crs": { "type": "name", "properties": { "name": "EPSG:4326" } },
        "features": features
    }))
    .unwrap()
}

/// A multipolygon of invented positions in longitude, latitude, as the BfN sends it.
fn square() -> Value {
    json!([[[
        [14.05, 50.85],
        [14.1, 50.85],
        [14.1, 50.9],
        [14.05, 50.9],
        [14.05, 50.85]
    ]]])
}

/// The properties of a national park in the shape of the BfN, with an invented name.
fn park_properties(name: &str) -> Value {
    json!({
        "GmlID": "Nationalparke.1", "OBJECTID": 1, "NAME": name, "BFN_ID": "NLP01",
        "BL": "SN", "ID": 1, "LEG_DATE": "1990-09-12", "LEG_LINK": "",
        "CDDA_CODE": 1, "IUCN_KAT": "II", "JAHR": 2025, "MAJ_ECO_T": "", "MARIN_AREA": 0,
        "FLAECHE": 9350.0, "STATUS": "festgesetzt"
    })
}

#[test]
fn a_multi_polygon_gives_an_area_with_its_name() {
    let areas = parse(
        collection(&json!([
            { "type": "Feature", "properties": park_properties(" Invented Park "), "geometry": { "type": "MultiPolygon", "coordinates": square() } },
        ])),
        AreaClass::Nationalpark,
    );
    assert_eq!(areas.len(), 1);
    assert_eq!(areas[0].name, "Invented Park");
    assert_eq!(areas[0].class, AreaClass::Nationalpark);
    assert_eq!(areas[0].source, AreaSource::Bfn);
    let exterior = &areas[0].shape.0[0].exterior().0;
    assert_eq!((exterior[0].x, exterior[0].y), (14.05, 50.85));
}

#[test]
fn the_field_zonierung_tells_the_core_zone() {
    let zone = |zone: &str| {
        json!({
            "type": "Feature",
            "properties": { "GmlID": "Zonierung.1", "OBJECTID": 1, "NAME": "Invented Reserve", "BFN_ID": "BR01", "ZONIERUNG": zone },
            "geometry": { "type": "MultiPolygon", "coordinates": square() }
        })
    };
    let areas = parse(
        collection(&json!([
            zone("Kernzone"),
            zone("Pflegezone"),
            zone("Entwicklungszone")
        ])),
        AreaClass::Biosphere,
    );
    let classes: Vec<AreaClass> = areas.iter().map(|area| area.class).collect();
    assert_eq!(
        classes,
        [
            AreaClass::BiosphereCore,
            AreaClass::Biosphere,
            AreaClass::Biosphere
        ]
    );
    // The field counts only in the layer of the zones.
    let other = parse(collection(&json!([zone("Kernzone")])), AreaClass::Ffh);
    assert_eq!(other[0].class, AreaClass::Ffh);
}

#[test]
fn a_polygon_without_a_name_and_a_point_and_a_bad_ring() {
    let areas = parse(
        collection(&json!([
            { "properties": { "NAME": "" }, "geometry": { "type": "Polygon", "coordinates": square()[0] } },
            { "properties": {}, "geometry": { "type": "Point", "coordinates": [14.1, 50.9] } },
            { "properties": {}, "geometry": { "type": "MultiPolygon", "coordinates": [[[["x", 1]]]] } },
            { "properties": {} },
        ])),
        AreaClass::Ffh,
    );
    assert_eq!(areas.len(), 1);
    assert_eq!(areas[0].name, "unnamed area");
    assert_eq!(areas[0].id, "");
}

#[test]
fn the_id_comes_from_bfn_id_then_gml_id_then_the_feature() {
    let feature = |id: Value, properties: Value| json!({ "type": "Feature", "id": id, "properties": properties, "geometry": { "type": "MultiPolygon", "coordinates": square() } });
    let areas = parse(
        collection(&json!([
            feature(json!("f.1"), park_properties("Park")),
            feature(
                json!("f.2"),
                json!({ "GmlID": "Naturparke.7", "BFN_ID": " " })
            ),
            feature(json!(31), json!({ "NAME": "Heath" })),
            feature(Value::Null, json!({ "BFN_ID": 12 })),
            feature(json!("f.5"), json!({ "BFN_ID": true })),
        ])),
        AreaClass::Naturpark,
    );
    let ids: Vec<&str> = areas.iter().map(|area| area.id.as_str()).collect();
    assert_eq!(ids, ["NLP01", "Naturparke.7", "31", "12", "f.5"]);
}

#[test]
fn one_bad_feature_drops_alone_and_the_layer_keeps_the_others() {
    let good = json!({ "type": "Feature", "properties": { "NAME": "Good" }, "geometry": { "type": "MultiPolygon", "coordinates": square() } });
    let collection = collection(&json!([
        { "properties": { "NAME": "Null" }, "geometry": { "type": "Polygon", "coordinates": null } },
        good,
    ]));
    assert_eq!(collection.features.total, 2);
    let names: Vec<String> = parse(collection, AreaClass::Ffh)
        .into_iter()
        .map(|area| area.name)
        .collect();
    assert_eq!(names, ["Good"]);
}

#[test]
fn a_feature_with_the_wrong_depth_or_a_bad_ring_drops() {
    let outer = square()[0][0].clone();
    let bad = json!([[14.06, 50.86], "x", [14.06, 50.86]]);
    let collection = collection(&json!([
        { "properties": { "NAME": "Depth" }, "geometry": { "type": "MultiPolygon", "coordinates": [[5]] } },
        { "properties": { "NAME": "Bad outer" }, "geometry": { "type": "Polygon", "coordinates": [bad, outer] } },
        { "properties": { "NAME": "Bad hole" }, "geometry": { "type": "Polygon", "coordinates": [outer, bad] } },
        5,
        { "properties": { "NAME": "No ring" }, "geometry": { "type": "MultiPolygon", "coordinates": [[]] } },
        { "properties": { "NAME": "Late type" }, "geometry": { "coordinates": [outer], "type": "Polygon" } },
    ]));
    assert_eq!(collection.features.total, 6);
    let areas = parse(collection, AreaClass::Ffh);
    let names: Vec<&str> = areas.iter().map(|area| area.name.as_str()).collect();
    assert_eq!(names, ["Late type"]);
    // An answer that is no list of features is the error of the layer.
    serde_json::from_str::<Collection>(r#"{"features":5}"#).unwrap_err();
}

#[test]
fn a_position_reads_its_first_two_numbers() {
    let read = |value: Value| serde_json::from_value::<Position>(value);
    assert_eq!(read(json!([14, 50.5, 300])).unwrap(), Position(14.0, 50.5));
    read(json!([14.0])).unwrap_err();
    read(json!([])).unwrap_err();
    read(json!(["x", 1])).unwrap_err();
    read(json!(1)).unwrap_err();
}

#[test]
fn the_box_of_germany_decides_about_the_bfn() {
    let saxony = (
        Coordinate {
            latitude: 50.85,
            longitude: 14.1,
        },
        Coordinate {
            latitude: 50.95,
            longitude: 14.3,
        },
    );
    assert!(touches_germany(saxony));
    let lisboa = (
        Coordinate {
            latitude: 38.7,
            longitude: -9.2,
        },
        Coordinate {
            latitude: 38.8,
            longitude: -9.1,
        },
    );
    assert!(!touches_germany(lisboa));
    assert!(attribution().ends_with(&YEAR.to_string()));
    assert!(short_attribution().len() < attribution().len());
}

#[test]
fn a_long_track_gives_several_filters_and_each_url_stays_below_the_limit() {
    // A zigzag of 3000 points from Leipzig to the east, 0.001° apart, with a swing of 0.01°.
    let line: Vec<Coordinate> = (0..3000)
        .map(|index| Coordinate {
            latitude: 51.3 + if index % 2 == 0 { 0.0 } else { 0.01 },
            longitude: 12.0 + f64::from(index) / 1000.0,
        })
        .collect();
    let filters = filters(WFS, &[line]).unwrap();
    assert!(filters.len() > 5, "{}", filters.len());
    for (layer, _) in LAYERS {
        for filter in &filters {
            let url = url(WFS, layer, filter).unwrap();
            assert!(
                url.as_str().len() <= filter::URL_LIMIT,
                "{}",
                url.as_str().len()
            );
        }
    }
    let longest = filters
        .iter()
        .map(|filter| url(WFS, "Biosphaerenreservate_Zonierung", filter).unwrap())
        .map(|url| url.as_str().len())
        .max()
        .unwrap();
    assert!(longest > filter::URL_LIMIT - 100, "{longest}");
    let first = url(WFS, "Naturparke", &filters[0]).unwrap();
    assert!(
        first.as_str().starts_with(
            "https://geodienste.bfn.de/ogc/wfs/schutzgebiet?SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&"
        ),
        "{first}"
    );
    assert!(
        first
            .as_str()
            .contains("&FILTER=%3Cfes%3AFilter+xmlns%3Afes")
    );
    assert!(first.as_str().ends_with("&COUNT=1000"));
}
