//! The protected areas of Germany from the WFS of the BfN, as GeoJSON in WGS 84. One request
//! per layer, one layer after the other. The licence is the GeoNutzV, and the BfN says that the
//! data is not suitable for planning: the legal borders are in the portals of the states.
//!
//! The capabilities name only `urn:ogc:def:crs:EPSG::25832`, but a request with
//! `SRSNAME=urn:ogc:def:crs:EPSG::4326` and a box in latitude, longitude gets GeoJSON with the
//! positions in longitude, latitude (checked on 2026-11-27). The parameters keep the order
//! `SERVICE`, `REQUEST`, `VERSION`: the server once refused another order.

use anyhow::{Context, Result};
use geo::{LineString, MultiPolygon, Polygon};
use serde::Deserialize;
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

/// The areas of the layers that answered, and a text for each layer that failed or that can
/// miss areas.
#[derive(Debug, Default)]
pub(crate) struct Layers {
    pub(crate) areas: Vec<Area>,
    pub(crate) problems: Vec<String>,
}

/// The areas of all layers in the box. A layer that fails or that reaches `COUNT` gives a
/// problem. When every layer fails, the result is the first error.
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
                    layers.problems.push(format!(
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
                    .problems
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
    let features = collection.features.len();
    Ok((parse(collection, class), features))
}

/// A GeoJSON answer.
#[derive(Debug, Deserialize)]
struct Collection {
    #[serde(default)]
    features: Vec<Feature>,
}

#[derive(Debug, Deserialize)]
struct Feature {
    #[serde(default)]
    properties: Option<Map<String, Value>>,
    #[serde(default)]
    geometry: Option<Value>,
}

/// The areas of the features with a polygon. The zones of a Biosphaerenreservat give the core
/// zone or the other zones.
fn parse(collection: Collection, class: AreaClass) -> Vec<Area> {
    collection
        .features
        .into_iter()
        .filter_map(|feature| {
            let properties = feature.properties.unwrap_or_default();
            let shape = shape(feature.geometry.as_ref()?)?;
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
                shape,
            })
        })
        .collect()
}

/// The polygons of a GeoJSON `Polygon` or `MultiPolygon`, the positions in longitude,
/// latitude. Another geometry type gives `None`.
fn shape(geometry: &Value) -> Option<MultiPolygon<f64>> {
    let coordinates = geometry.get("coordinates")?;
    let polygons: Vec<&Value> = match geometry.get("type")?.as_str()? {
        "Polygon" => vec![coordinates],
        "MultiPolygon" => coordinates.as_array()?.iter().collect(),
        _ => return None,
    };
    let shape = MultiPolygon::new(polygons.into_iter().filter_map(polygon).collect());
    (!shape.0.is_empty()).then_some(shape)
}

/// One polygon: the outer ring first, then the holes. A ring that does not parse drops.
fn polygon(rings: &Value) -> Option<Polygon<f64>> {
    let mut rings = rings.as_array()?.iter().filter_map(ring);
    let exterior = rings.next()?;
    Some(Polygon::new(exterior, rings.collect()))
}

/// The positions of one ring: the first two numbers of each position.
fn ring(ring: &Value) -> Option<LineString<f64>> {
    ring.as_array()?
        .iter()
        .map(|position| {
            let position = position.as_array()?;
            Some((position.first()?.as_f64()?, position.get(1)?.as_f64()?))
        })
        .collect::<Option<Vec<_>>>()
        .map(LineString::from)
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
