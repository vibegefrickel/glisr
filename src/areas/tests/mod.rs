mod bfn_layers;
mod offline;
mod outcomes;
mod overpass_fetch;
mod plan;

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

/// A closed way of OSM around the box of `corners`, with an id of its own, as Overpass gives it.
fn osm_way(tags: &Value, west: f64, east: f64, south: f64) -> Value {
    static NEXT_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let id = NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let geometry: Vec<Value> = corners(west, east, south)
        .iter()
        .map(|&(lon, lat)| json!({ "lat": lat, "lon": lon }))
        .collect();
    json!({ "type": "way", "id": id, "tags": tags, "geometry": geometry })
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
        .inspect(|write| assert_eq!(write.mark, AreaMark::Set))
        .flat_map(|write| write.sections)
        .collect();
    (sections, fetched.note())
}

/// The note of a partial result.
fn partial(fetched: &Fetched) -> String {
    assert!(fetched.failed(), "a complete result: {fetched:?}");
    fetched.note().unwrap()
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
