//! The protected areas of Germany from the WFS of the BfN, as GeoJSON in WGS 84. One request
//! per layer, one layer after the other. The licence is the GeoNutzV, and the BfN says that the
//! data is not suitable for planning: the legal borders are in the portals of the states.
//!
//! The capabilities name only `urn:ogc:def:crs:EPSG::25832`, but a request with
//! `SRSNAME=urn:ogc:def:crs:EPSG::4326` and a box in latitude, longitude gets GeoJSON with the
//! positions in longitude, latitude (checked on 2026-11-27). The parameters keep the order
//! `SERVICE`, `REQUEST`, `VERSION`: the server once refused another order.

mod geojson;
#[cfg(test)]
mod tests;

use anyhow::{Context, Result};
use geo::{LineString, MultiPolygon, Polygon};
use serde_json::{Map, Value};

use self::geojson::{Collection, Position};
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
