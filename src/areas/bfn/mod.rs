//! The protected areas of Germany from the WFS of the BfN, as GeoJSON in WGS 84. Each layer gets
//! one request per filter along the track (`filter`), one request after the other. The licence
//! is the GeoNutzV, and the BfN says that the data is not suitable for planning: the legal
//! borders are in the portals of the states.
//!
//! The capabilities name only `urn:ogc:def:crs:EPSG::25832`, but a request with
//! `SRSNAME=urn:ogc:def:crs:EPSG::4326` gets GeoJSON with the positions in longitude, latitude
//! (checked on 2026-11-27). The parameters keep the order `SERVICE`, `REQUEST`, `VERSION`: the
//! server once refused another order.

mod filter;
mod geojson;
#[cfg(test)]
mod tests;

use std::{collections::HashSet, time::Duration};

use anyhow::Result;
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

/// The attribution of the BfN data in the data sources of the help.
pub(crate) fn attribution() -> String {
    format!("© Bundesamt für Naturschutz (BfN) {YEAR}")
}

/// The wait before the one retry of a failed request. A long track sends many requests to each
/// layer, and one failed request makes the whole fetch partial, so the stored areas stay and the
/// next fetch sends every request again. A short wait lets a busy server recover.
pub(crate) const RETRY_WAIT: Duration = Duration::from_secs(2);

/// The most features of one answer. A request with this many features can miss some.
const COUNT: usize = 1000;

/// The coordinate system of the request and the answer.
const WGS84: &str = "urn:ogc:def:crs:EPSG::4326";

/// The prefix of the type names of the WFS. The WMS names the layers without it.
const PREFIX: &str = "schutzgebiet:";

/// The layers of the WFS and their classes. The other layers of the BfN stay out, because the
/// maintainer plans only around these two (2026-12-06).
pub(crate) const LAYERS: [(&str, AreaClass); 2] = [
    ("Nationalparke", AreaClass::Nationalpark),
    ("Naturschutzgebiete", AreaClass::Naturschutzgebiet),
];

/// The property of the name of an area.
const NAME: &str = "NAME";

/// The properties of the id of an area, the first one that the feature has: the id of the area
/// at the BfN, then the id of the feature in the layer.
const IDS: [&str; 2] = ["BFN_ID", "GmlID"];

/// The box of Germany with a margin. Only the parts of a track inside it ask the BfN.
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

/// The filters of the requests along `lines`, each URL below `base` at most
/// `filter::URL_LIMIT` bytes. A track without a part near Germany gives no filter.
pub(crate) fn filters(base: &str, lines: &[Vec<Coordinate>]) -> Result<Vec<String>> {
    let mut longest = 0;
    for (layer, _) in LAYERS {
        longest = longest.max(url(base, layer, "")?.as_str().len());
    }
    Ok(filter::filters(
        lines,
        filter::URL_LIMIT.saturating_sub(longest),
    ))
}

/// The areas of all layers along the track, one request per filter. A layer that fails or
/// that reaches `COUNT` gives a text. When every layer fails, the result is the first error. A
/// layer that fails its retry with a network error, a 5xx or 429 ends the fetch with that error:
/// a service that hangs costs `TIMEOUT` per request, and without the stop, the 2 layers wait
/// 8 minutes.
pub(crate) async fn areas(
    client: &reqwest::Client,
    (base, retry): (&str, Duration),
    filters: &[String],
) -> Result<Layers> {
    let mut layers = Layers::default();
    let mut first_error = None;
    let mut answered = 0;
    for (layer, class) in LAYERS {
        match layer_areas(client, (base, retry), (layer, class), filters).await {
            Ok((found, full)) => {
                answered += 1;
                if full {
                    tracing::warn!(layer, "the BfN gave the most features of one answer");
                    layers.full.push(format!(
                        "The BfN layer {layer} has {COUNT} areas or more here, so some can be missing."
                    ));
                }
                layers.areas.extend(found);
            }
            Err(failure) => {
                let down = matches!(failure, Failure::Retry(_));
                let error = failure
                    .into_error()
                    .context(format!("the layer {PREFIX}{layer}"));
                tracing::warn!(
                    error = format!("{error:#}"),
                    layer,
                    "fetch a layer of the BfN"
                );
                if down {
                    return Err(error);
                }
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

/// The areas of one layer along the track, and `true` when a request reached `COUNT`. An area
/// that two requests give stays once. A request that fails a second time after `retry` ends the
/// layer with the failure of the retry.
async fn layer_areas(
    client: &reqwest::Client,
    (base, retry): (&str, Duration),
    (layer, class): (&str, AreaClass),
    filters: &[String],
) -> Result<(Vec<Area>, bool), Failure> {
    let mut areas = Vec::new();
    let mut ids = HashSet::new();
    let mut full = false;
    for filter in filters {
        let url = url(base, layer, filter).map_err(Failure::Final)?;
        let collection = match get(client, url.clone()).await {
            Err(Failure::Retry(error)) => {
                tracing::warn!(
                    error = format!("{error:#}"),
                    layer,
                    "a request to the BfN failed, one retry follows"
                );
                tokio::time::sleep(retry).await;
                get(client, url).await
            }
            first => first,
        }?;
        full |= collection.features.total >= COUNT;
        areas.extend(
            parse(collection, class)
                .into_iter()
                .filter(|area| area.id.is_empty() || ids.insert(area.id.clone())),
        );
    }
    Ok((areas, full))
}

/// A failed request: a retry can help after a network error, a 5xx status or 429. A retry
/// cannot help after another status or an answer that does not parse.
enum Failure {
    Retry(anyhow::Error),
    Final(anyhow::Error),
}

impl Failure {
    fn into_error(self) -> anyhow::Error {
        match self {
            Self::Retry(error) | Self::Final(error) => error,
        }
    }
}

/// The GeoJSON answer of `url`.
async fn get(client: &reqwest::Client, url: reqwest::Url) -> Result<Collection, Failure> {
    let host = url.host_str().unwrap_or_default().to_owned();
    let network = |error: reqwest::Error, what: &str| {
        Failure::Retry(anyhow::Error::new(error).context(format!("{what} {host}")))
    };
    let response = client
        .get(url)
        .send()
        .await
        .map_err(|error| network(error, "request to"))?;
    let status = response.status();
    if !status.is_success() {
        let error = anyhow::anyhow!("request to {host}: HTTP status {status}");
        return Err(
            if status.is_server_error() || status == reqwest::StatusCode::TOO_MANY_REQUESTS {
                Failure::Retry(error)
            } else {
                Failure::Final(error)
            },
        );
    }
    let bytes = response
        .bytes()
        .await
        .map_err(|error| network(error, "read the answer of"))?;
    serde_json::from_slice(&bytes).map_err(|error| {
        Failure::Final(anyhow::Error::new(error).context(format!("parse the answer of {host}")))
    })
}

/// One page of `layer`: its areas and the number of features that the answer held, also those
/// without a polygon. The page starts at feature `start`. A failed request gets one retry after
/// `RETRY_WAIT`. The copy into the offline file reads a layer page by page: the first page with
/// fewer than `count` features is the last.
pub(crate) async fn page(
    client: &reqwest::Client,
    base: &str,
    (layer, class): (&str, AreaClass),
    (start, count): (usize, usize),
) -> Result<(Vec<Area>, usize)> {
    let url = page_url(base, layer, (start, count))?;
    let collection = match get(client, url.clone()).await {
        Err(Failure::Retry(error)) => {
            tracing::warn!(
                error = format!("{error:#}"),
                layer,
                "retry a page of the BfN"
            );
            tokio::time::sleep(RETRY_WAIT).await;
            get(client, url).await
        }
        first => first,
    }
    .map_err(Failure::into_error)?;
    let features = collection.features.total;
    Ok((parse(collection, class), features))
}

/// The URL of the page of `layer` that starts at `start`. `STARTINDEX` follows the layer, so the
/// order of the first three parameters stays.
fn page_url(base: &str, layer: &str, (start, count): (usize, usize)) -> Result<reqwest::Url> {
    let type_name = format!("{PREFIX}{layer}");
    http::url(
        base,
        "",
        &[
            ("SERVICE", "WFS"),
            ("REQUEST", "GetFeature"),
            ("VERSION", "2.0.0"),
            ("TYPENAMES", &type_name),
            ("STARTINDEX", &start.to_string()),
            ("OUTPUTFORMAT", "GEOJSON"),
            ("SRSNAME", WGS84),
            ("COUNT", &count.to_string()),
        ],
    )
}

/// The URL of the request of `layer` with `filter`.
fn url(base: &str, layer: &str, filter: &str) -> Result<reqwest::Url> {
    let type_name = format!("{PREFIX}{layer}");
    let count = COUNT.to_string();
    http::url(
        base,
        "",
        &[
            ("SERVICE", "WFS"),
            ("REQUEST", "GetFeature"),
            ("VERSION", "2.0.0"),
            ("TYPENAMES", &type_name),
            ("OUTPUTFORMAT", "GEOJSON"),
            ("SRSNAME", WGS84),
            ("FILTER", filter),
            ("COUNT", &count),
        ],
    )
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

/// The areas of the features with a polygon.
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
