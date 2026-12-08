//! The read of one line of the GeoJSON sequence of `osmium export` and its classes, pure: a POI,
//! a protected area, a place, or none of them.

use std::collections::HashMap;

use anyhow::Context;
use geo::{Centroid, MultiPolygon, Point, Polygon};
use serde::Deserialize;
use serde_json::Value;

use super::{
    filter::PLACE_KINDS,
    shape::{Rings, line, multi_polygon},
};
use crate::{
    areas::overpass,
    model::{AreaClass, Coordinate, Poi, PoiCategory},
    pois::{categories, facts},
};

/// The byte that starts each record of a GeoJSON text sequence (RFC 8142).
const RECORD_SEPARATOR: u8 = 0x1E;

/// One feature of the export with the attributes `@type` and `@id` among its properties.
#[derive(Debug, Deserialize)]
struct Feature {
    geometry: Geometry,
    properties: HashMap<String, Value>,
}

/// The geometries of `osmium export`: a node, a way that is no area, an area.
#[derive(Debug, Deserialize)]
#[serde(tag = "type", content = "coordinates")]
enum Geometry {
    Point([f64; 2]),
    LineString(Vec<[f64; 2]>),
    Polygon(Vec<Vec<[f64; 2]>>),
    MultiPolygon(Rings),
}

/// A protected area of OSM, before the write.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct OsmArea {
    pub(crate) class: AreaClass,
    pub(crate) name: String,
    /// `way/123` or `relation/456`.
    pub(crate) area_id: String,
    pub(crate) rings: Rings,
}

/// A city, a town, a village or a hamlet.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Place {
    pub(crate) name: String,
    /// The value of `place`.
    pub(crate) kind: String,
    pub(crate) at: Coordinate,
    /// The tag `population`, 0 without a number.
    pub(crate) population: i64,
}

/// What a feature gives the offline file. One feature can give a POI and an area.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Record {
    Poi(Poi),
    Area(OsmArea),
    Place(Place),
}

/// The records of one line. An empty line gives none, and a line that does not parse is an error.
pub(crate) fn records(line: &[u8]) -> anyhow::Result<Vec<Record>> {
    let line = line.strip_prefix(&[RECORD_SEPARATOR]).unwrap_or(line);
    if line.trim_ascii().is_empty() {
        return Ok(Vec::new());
    }
    let feature: Feature = serde_json::from_slice(line).context("read a GeoJSON feature")?;
    Ok(classes(&feature))
}

/// The records of a feature.
fn classes(feature: &Feature) -> Vec<Record> {
    let text = |key: &str| feature.properties.get(key).and_then(Value::as_str);
    let osm_id = format!(
        "{}/{}",
        text("@type").unwrap_or("node"),
        feature.properties.get("@id").unwrap_or(&Value::Null)
    );
    let mut tags: HashMap<String, String> = feature
        .properties
        .iter()
        .filter(|(key, _)| !key.starts_with('@'))
        .filter_map(|(key, value)| Some((key.clone(), value.as_str()?.to_owned())))
        .collect();
    let mut records = Vec::new();
    if let Some(class) = overpass::class(&tags)
        && let Some(rings) = area_rings(&feature.geometry)
    {
        records.push(Record::Area(OsmArea {
            class,
            name: tags
                .get("name")
                .map_or("unnamed area", String::as_str)
                .to_owned(),
            area_id: osm_id.clone(),
            rings,
        }));
    }
    if let Geometry::Point([longitude, latitude]) = feature.geometry
        && text("@type") == Some("node")
        && let Some(place) = place(&tags, at(latitude, longitude))
    {
        records.push(Record::Place(place));
    }
    if let Some(category) = categories::category_of(&tags, &PoiCategory::ALL)
        && let Some(at) = centre(&feature.geometry)
    {
        records.push(Record::Poi(Poi {
            osm_id,
            category,
            name: tags.remove("name"),
            at,
            at_m: 0,
            off_m: 0,
            opening_hours: tags.remove("opening_hours"),
            tags: facts::kept(&tags),
        }));
    }
    records
}

/// The rings of an area, `None` for a node or a line.
fn area_rings(geometry: &Geometry) -> Option<Rings> {
    match geometry {
        Geometry::Polygon(rings) => Some(vec![rings.clone()]),
        Geometry::MultiPolygon(rings) => Some(rings.clone()),
        Geometry::Point(_) | Geometry::LineString(_) => None,
    }
}

/// The place of a node with a wanted `place` tag and a name.
fn place(tags: &HashMap<String, String>, at: Coordinate) -> Option<Place> {
    let kind = tags
        .get("place")
        .filter(|kind| PLACE_KINDS.contains(&kind.as_str()))?;
    Some(Place {
        name: tags.get("name")?.clone(),
        kind: kind.clone(),
        at,
        population: tags
            .get("population")
            .and_then(|number| number.trim().parse().ok())
            .unwrap_or(0),
    })
}

/// The node, or the centroid of a line or an area.
fn centre(geometry: &Geometry) -> Option<Coordinate> {
    let point: Point<f64> = match geometry {
        Geometry::Point([longitude, latitude]) => Point::new(*longitude, *latitude),
        Geometry::LineString(positions) => line(positions).centroid()?,
        Geometry::Polygon(rings) => {
            let (outline, holes) = rings.split_first()?;
            Polygon::new(line(outline), holes.iter().map(|hole| line(hole)).collect()).centroid()?
        }
        Geometry::MultiPolygon(rings) => {
            let shape: MultiPolygon<f64> = multi_polygon(rings);
            shape.centroid()?
        }
    };
    Some(at(point.y(), point.x()))
}

/// The coordinate of a latitude and a longitude.
const fn at(latitude: f64, longitude: f64) -> Coordinate {
    Coordinate {
        latitude,
        longitude,
    }
}

#[cfg(test)]
mod tests;
