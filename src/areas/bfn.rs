//! The protected areas of Germany from the WFS of the BfN, as GeoJSON in WGS 84. One request
//! per layer, one layer after the other. The licence is the GeoNutzV, and the BfN says that the
//! data is not suitable for planning: the legal borders are in the portals of the states.
//!
//! The capabilities name only `urn:ogc:def:crs:EPSG::25832`, but a request with
//! `SRSNAME=urn:ogc:def:crs:EPSG::4326` and a box in latitude, longitude gets GeoJSON with the
//! positions in longitude, latitude (checked on 2026-11-27). The parameters keep the order
//! `SERVICE`, `REQUEST`, `VERSION`: the server once refused another order.

use std::fmt;

use anyhow::{Context, Result};
use geo::{LineString, MultiPolygon, Polygon};
use serde::{
    Deserialize, Deserializer,
    de::{self, IgnoredAny, SeqAccess, Visitor},
};
use serde_json::{Map, Value};

use super::sections::Area;
use crate::{
    http,
    model::{AreaClass, AreaSource, Coordinate},
};

/// The WFS of the protected areas of the BfN.
pub(crate) const WFS: &str = "https://geodienste.bfn.de/ogc/wfs/schutzgebiet";

/// The WMS of the protected areas of the BfN, for the overlay of the map.
pub(crate) const WMS: &str = "https://geodienste.bfn.de/ogc/wms/schutzgebiet";

/// The year of the data in the attribution. The capabilities of the WFS name 2023 to 2025 for
/// the layers, most of them 2025.
pub(crate) const YEAR: i16 = 2025;

/// The attribution of the BfN data below the map.
pub(crate) fn attribution() -> String {
    format!("© Bundesamt für Naturschutz (BfN) {YEAR}")
}

/// The short attribution for a narrow box.
pub(crate) fn short_attribution() -> String {
    format!("© BfN {YEAR}")
}

/// The most features of one answer. A layer with this many features in the box can miss some.
const COUNT: usize = 1000;

/// The coordinate system of the request and the answer.
const WGS84: &str = "urn:ogc:def:crs:EPSG::4326";

/// The prefix of the type names of the WFS. The WMS names the layers without it.
const PREFIX: &str = "schutzgebiet:";

/// The layers of the WFS and their classes. The zones of the Biosphaerenreservate tell the core
/// zone apart, so the layer of the whole reserves stays out.
const LAYERS: [(&str, AreaClass); 8] = [
    ("Nationalparke", AreaClass::Nationalpark),
    ("Nationale_Naturmonumente", AreaClass::Naturmonument),
    ("Naturschutzgebiete", AreaClass::Naturschutzgebiet),
    ("Biosphaerenreservate_Zonierung", AreaClass::Biosphere),
    ("Fauna_Flora_Habitat_Gebiete", AreaClass::Ffh),
    ("Vogelschutzgebiete", AreaClass::Vogelschutz),
    ("Landschaftsschutzgebiete", AreaClass::Landschaftsschutz),
    ("Naturparke", AreaClass::Naturpark),
];

/// The property of the name of an area.
const NAME: &str = "NAME";

/// The properties of the id of an area, the first one that the feature has: the id of the area
/// at the BfN, then the id of the feature in the layer.
const IDS: [&str; 2] = ["BFN_ID", "GmlID"];

/// The property of the zone of a Biosphaerenreservat, and the value of the core zone.
const ZONE: &str = "ZONIERUNG";
const CORE_ZONE: &str = "Kernzone";

/// The box of Germany with a margin. A track outside it does not ask the BfN.
const GERMANY: (Coordinate, Coordinate) = (
    Coordinate {
        latitude: 47.2,
        longitude: 5.8,
    },
    Coordinate {
        latitude: 55.1,
        longitude: 15.1,
    },
);

/// `true` when the box of a track meets the box of Germany, so the BfN can have areas there.
pub(crate) fn touches_germany((south_west, north_east): (Coordinate, Coordinate)) -> bool {
    south_west.latitude <= GERMANY.1.latitude
        && north_east.latitude >= GERMANY.0.latitude
        && south_west.longitude <= GERMANY.1.longitude
        && north_east.longitude >= GERMANY.0.longitude
}

/// The areas of the layers that answered, a text for each layer that failed, and a text for
/// each layer that reached `COUNT` and can miss areas.
#[derive(Debug, Default)]
pub(crate) struct Layers {
    pub(crate) areas: Vec<Area>,
    /// A new fetch can complete these layers, so the fetch keeps the stored areas.
    pub(crate) failed: Vec<String>,
    /// A new fetch gives the same answer for these layers, so the fetch stores the areas.
    pub(crate) full: Vec<String>,
}

/// The areas of all layers in the box. A layer that fails or that reaches `COUNT` gives a
/// text. When every layer fails, the result is the first error.
pub(crate) async fn areas(
    client: &reqwest::Client,
    base: &str,
    bounds: (Coordinate, Coordinate),
) -> Result<Layers> {
    let mut layers = Layers::default();
    let mut first_error = None;
    let mut answered = 0;
    for (layer, class) in LAYERS {
        match layer_areas(client, base, layer, class, bounds).await {
            Ok((found, features)) => {
                answered += 1;
                if features >= COUNT {
                    tracing::warn!(layer, "the BfN gave the most features of one answer");
                    layers.full.push(format!(
                        "The BfN layer {layer} has {COUNT} areas or more here, so some can be missing."
                    ));
                }
                layers.areas.extend(found);
            }
            Err(error) => {
                tracing::warn!(
                    error = format!("{error:#}"),
                    layer,
                    "fetch a layer of the BfN"
                );
                layers
                    .failed
                    .push(format!("The BfN layer {layer} does not answer."));
                first_error.get_or_insert(error);
            }
        }
    }
    match first_error {
        Some(error) if answered == 0 => Err(error),
        _ => Ok(layers),
    }
}

/// The areas of one layer in the box, and the number of its features.
async fn layer_areas(
    client: &reqwest::Client,
    base: &str,
    layer: &str,
    class: AreaClass,
    bounds: (Coordinate, Coordinate),
) -> Result<(Vec<Area>, usize)> {
    let (south_west, north_east) = bounds;
    let bbox = format!(
        "{},{},{},{},{WGS84}",
        south_west.latitude, south_west.longitude, north_east.latitude, north_east.longitude
    );
    let type_name = format!("{PREFIX}{layer}");
    let count = COUNT.to_string();
    let url = http::url(
        base,
        "",
        &[
            ("SERVICE", "WFS"),
            ("REQUEST", "GetFeature"),
            ("VERSION", "2.0.0"),
            ("TYPENAMES", &type_name),
            ("OUTPUTFORMAT", "GEOJSON"),
            ("SRSNAME", WGS84),
            ("BBOX", &bbox),
            ("COUNT", &count),
        ],
    )?;
    let collection: Collection = http::get_json(client, url)
        .await
        .with_context(|| format!("the layer {type_name}"))?;
    let features = collection.features.total;
    Ok((parse(collection, class), features))
}

/// A GeoJSON answer.
#[derive(Debug, Deserialize)]
struct Collection {
    #[serde(default)]
    features: Features,
}

/// The features of an answer that read, and the number of all features. Each feature reads on
/// its own, so a feature with bad coordinates drops alone and the layer keeps the others.
#[derive(Debug, Default)]
struct Features {
    read: Vec<Feature>,
    total: usize,
}

impl<'de> Deserialize<'de> for Features {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_seq(FeaturesVisitor)
    }
}

/// Reads one feature at a time into a `Value`, then into a typed `Feature`. Only the `Value` of
/// one feature lives at a time: a layer of many large areas keeps typed positions, about a tenth
/// of the memory of a `Value`.
struct FeaturesVisitor;

impl<'de> Visitor<'de> for FeaturesVisitor {
    type Value = Features;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a list of GeoJSON features")
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Features, A::Error> {
        let mut features = Features::default();
        while let Some(value) = seq.next_element::<Value>()? {
            features.total += 1;
            match Feature::read(value) {
                Ok(feature) => features.read.push(feature),
                Err(error) => {
                    tracing::warn!(%error, "skip a feature of the BfN that does not read");
                }
            }
        }
        Ok(features)
    }
}

/// One feature with its polygons.
#[derive(Debug)]
struct Feature {
    id: Option<Value>,
    properties: Map<String, Value>,
    polygons: Vec<Vec<Vec<Position>>>,
}

/// One feature as the JSON gives it, before the coordinates read.
#[derive(Debug, Deserialize)]
struct RawFeature {
    #[serde(default)]
    id: Option<Value>,
    #[serde(default)]
    properties: Option<Map<String, Value>>,
    #[serde(default)]
    geometry: Option<RawGeometry>,
}

#[derive(Debug, Deserialize)]
struct RawGeometry {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    coordinates: Value,
}

impl Feature {
    /// The feature of `value`. A `Polygon` or a `MultiPolygon` whose coordinates do not read is
    /// an error. Another geometry type, or no geometry, gives no polygon.
    fn read(value: Value) -> serde_json::Result<Self> {
        let raw: RawFeature = serde_json::from_value(value)?;
        let polygons = match raw.geometry {
            Some(RawGeometry { kind, coordinates }) if kind == "Polygon" => {
                vec![serde_json::from_value(coordinates)?]
            }
            Some(RawGeometry { kind, coordinates }) if kind == "MultiPolygon" => {
                serde_json::from_value(coordinates)?
            }
            _ => Vec::new(),
        };
        Ok(Self {
            id: raw.id,
            properties: raw.properties.unwrap_or_default(),
            polygons,
        })
    }
}

/// One position: the first two numbers, the longitude and the latitude. A third number, the
/// elevation, drops.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Position(f64, f64);

impl<'de> Deserialize<'de> for Position {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_seq(PositionVisitor)
    }
}

/// Reads a position without a buffer.
struct PositionVisitor;

impl<'de> Visitor<'de> for PositionVisitor {
    type Value = Position;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a GeoJSON position")
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Position, A::Error> {
        let longitude = seq
            .next_element()?
            .ok_or_else(|| de::Error::invalid_length(0, &"a GeoJSON position"))?;
        let latitude = seq
            .next_element()?
            .ok_or_else(|| de::Error::invalid_length(1, &"a GeoJSON position"))?;
        while seq.next_element::<IgnoredAny>()?.is_some() {}
        Ok(Position(longitude, latitude))
    }
}

/// The id of a feature: the first property of `IDS`, else the id of the GeoJSON feature, else
/// nothing.
fn feature_id(id: Option<&Value>, properties: &Map<String, Value>) -> String {
    let text = |value: &Value| match value {
        Value::String(text) => Some(text.trim().to_owned()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    };
    IDS.iter()
        .filter_map(|key| properties.get(*key))
        .chain(id)
        .filter_map(text)
        .find(|id| !id.is_empty())
        .unwrap_or_default()
}

/// The areas of the features with a polygon. The zones of a Biosphaerenreservat give the core
/// zone or the other zones.
fn parse(collection: Collection, class: AreaClass) -> Vec<Area> {
    collection
        .features
        .read
        .into_iter()
        .filter_map(|feature| {
            let shape = shape(feature.polygons)?;
            let properties = feature.properties;
            let id = feature_id(feature.id.as_ref(), &properties);
            let text = |key: &str| properties.get(key).and_then(Value::as_str).map(str::trim);
            let class = if class == AreaClass::Biosphere && text(ZONE) == Some(CORE_ZONE) {
                AreaClass::BiosphereCore
            } else {
                class
            };
            let name = text(NAME)
                .filter(|name| !name.is_empty())
                .unwrap_or("unnamed area")
                .to_owned();
            Some(Area {
                source: AreaSource::Bfn,
                class,
                name,
                id,
                shape,
            })
        })
        .collect()
}

/// The polygons of a feature, the positions in longitude, latitude. A feature without a polygon
/// gives `None`.
fn shape(polygons: Vec<Vec<Vec<Position>>>) -> Option<MultiPolygon<f64>> {
    let shape = MultiPolygon::new(polygons.into_iter().filter_map(polygon).collect());
    (!shape.0.is_empty()).then_some(shape)
}

/// One polygon: the outer ring first, then the holes. A polygon without a ring drops. A ring
/// with a bad position drops the whole feature in `Feature::read`, so a hole never becomes the
/// outer ring.
fn polygon(rings: Vec<Vec<Position>>) -> Option<Polygon<f64>> {
    let mut rings = rings.into_iter().map(ring);
    let exterior = rings.next()?;
    Some(Polygon::new(exterior, rings.collect()))
}

/// The line of one ring.
fn ring(positions: Vec<Position>) -> LineString<f64> {
    positions
        .into_iter()
        .map(|Position(longitude, latitude)| (longitude, latitude))
        .collect()
}

#[cfg(test)]
mod tests {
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
}
