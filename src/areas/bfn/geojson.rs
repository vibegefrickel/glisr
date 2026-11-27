//! The read of a GeoJSON answer of the WFS: one feature at a time, with typed positions, so a
//! feature with bad coordinates drops alone.

use std::fmt;

use serde::{
    Deserialize, Deserializer,
    de::{self, IgnoredAny, SeqAccess, Visitor},
};
use serde_json::{Map, Value};

/// A GeoJSON answer.
#[derive(Debug, Deserialize)]
pub(super) struct Collection {
    #[serde(default)]
    pub(super) features: Features,
}

/// The features of an answer that read, and the number of all features. Each feature reads on
/// its own, so a feature with bad coordinates drops alone and the layer keeps the others.
#[derive(Debug, Default)]
pub(super) struct Features {
    pub(super) read: Vec<Feature>,
    pub(super) total: usize,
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
pub(super) struct Feature {
    pub(super) id: Option<Value>,
    pub(super) properties: Map<String, Value>,
    pub(super) polygons: Vec<Vec<Vec<Position>>>,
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
pub(super) struct Position(pub(super) f64, pub(super) f64);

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
