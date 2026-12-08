//! The shapes and the boxes of the offline file, pure: the rings of a multipolygon in the GeoJSON
//! order, their text in the file, and the boxes of the R*Tree indexes.

use anyhow::Context;
use geo::{Coord, LineString, MultiPolygon, Polygon, Rect};
use serde::{Deserialize, Serialize};

use crate::model::Coordinate;

/// The polygons of a multipolygon, each a list of rings, each ring a list of positions
/// `[longitude, latitude]`. The first ring of a polygon is its outline, the others are holes.
pub(crate) type Rings = Vec<Vec<Vec<[f64; 2]>>>;

/// The GeoJSON text of a multipolygon in the columns `areas.shape` and `coverage.shape`.
#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type", content = "coordinates")]
enum Text {
    MultiPolygon(Rings),
}

/// The GeoJSON text of `rings`, each position rounded to 6 decimals (about 0.1 m), so the text
/// of the offline file stays short.
pub(crate) fn text(mut rings: Rings) -> anyhow::Result<String> {
    for position in rings.iter_mut().flatten().flatten() {
        *position = position.map(|value| (value * 1e6).round() / 1e6);
    }
    serde_json::to_string(&Text::MultiPolygon(rings)).context("write a shape")
}

/// The rings of a GeoJSON text of `text`.
pub(crate) fn read(text: &str) -> anyhow::Result<Rings> {
    let Text::MultiPolygon(rings) = serde_json::from_str(text).context("read a shape")?;
    Ok(rings)
}

/// The `geo` shape of `rings`, for the sections and the containment checks.
pub(crate) fn multi_polygon(rings: &Rings) -> MultiPolygon<f64> {
    MultiPolygon(
        rings
            .iter()
            .filter_map(|polygon| {
                let (outline, holes) = polygon.split_first()?;
                Some(Polygon::new(
                    line(outline),
                    holes.iter().map(|hole| line(hole)).collect(),
                ))
            })
            .collect(),
    )
}

/// The `geo` ring of positions.
pub(crate) fn line(positions: &[[f64; 2]]) -> LineString<f64> {
    LineString::from(positions.to_vec())
}

/// The box of `positions`, `None` without a position.
pub(crate) fn bounds<'a>(mut positions: impl Iterator<Item = &'a [f64; 2]>) -> Option<Rect<f64>> {
    let first = *positions.next()?;
    let (low, high) = positions.fold((first, first), |(low, high), position| {
        (
            [low[0].min(position[0]), low[1].min(position[1])],
            [high[0].max(position[0]), high[1].max(position[1])],
        )
    });
    Some(Rect::new(coord(low), coord(high)))
}

/// The `geo` coordinate of a position.
const fn coord(position: [f64; 2]) -> Coord<f64> {
    Coord {
        x: position[0],
        y: position[1],
    }
}

/// The metres of one degree of latitude.
const METRES_PER_DEGREE: f64 = 111_320.0;

/// The box around `at` that holds every point within `radius_m`. Near a pole, the box takes every
/// longitude.
pub(crate) fn around(at: Coordinate, radius_m: f64) -> Rect<f64> {
    let latitude = radius_m / METRES_PER_DEGREE;
    let width = at.latitude.to_radians().cos() * METRES_PER_DEGREE;
    let longitude = if width > radius_m {
        radius_m / width
    } else {
        180.0
    };
    Rect::new(
        Coord {
            x: at.longitude - longitude,
            y: at.latitude - latitude,
        },
        Coord {
            x: at.longitude + longitude,
            y: at.latitude + latitude,
        },
    )
}

#[cfg(test)]
mod tests {
    use geo::{Contains, Distance, Haversine, Point};

    use super::*;

    fn square(west: f64, south: f64, size: f64) -> Vec<[f64; 2]> {
        vec![
            [west, south],
            [west + size, south],
            [west + size, south + size],
            [west, south + size],
            [west, south],
        ]
    }

    #[test]
    fn a_shape_keeps_its_rings_through_the_text() {
        let rings = vec![vec![square(10.0, 50.0, 1.0), square(10.25, 50.25, 0.5)]];
        let text = text(rings.clone()).unwrap();
        assert!(text.starts_with("{\"type\":\"MultiPolygon\",\"coordinates\":[[[[10.0,50.0]"));
        assert_eq!(read(&text).unwrap(), rings);
        read("{\"type\":\"Point\",\"coordinates\":[1,2]}").unwrap_err();
    }

    #[test]
    fn the_text_rounds_each_position_to_six_decimals() {
        let rings = vec![vec![vec![[10.123_456_789, -50.000_000_4]]]];
        let text = text(rings).unwrap();
        assert!(text.contains("[[[[10.123457,-50.0]]]]"), "{text}");
    }

    #[test]
    fn the_holes_of_a_polygon_stay_outside_its_shape() {
        let rings = vec![
            vec![square(10.0, 50.0, 1.0), square(10.25, 50.25, 0.5)],
            Vec::new(),
        ];
        let shape = multi_polygon(&rings);
        assert_eq!(shape.0.len(), 1);
        assert!(shape.contains(&Point::new(10.1, 50.1)));
        assert!(!shape.contains(&Point::new(10.5, 50.5)));
    }

    #[test]
    fn the_box_of_positions_spans_the_extremes() {
        let positions = [[10.0, 51.0], [12.5, 50.0], [11.0, 52.0]];
        let rect = bounds(positions.iter()).unwrap();
        assert_eq!(rect.min(), Coord { x: 10.0, y: 50.0 });
        assert_eq!(rect.max(), Coord { x: 12.5, y: 52.0 });
        assert_eq!(bounds([].iter()), None);
    }

    #[test]
    fn the_box_around_a_point_holds_its_radius() {
        let at = Coordinate {
            latitude: 50.0,
            longitude: 14.0,
        };
        let rect = around(at, 10_000.0);
        let centre = Point::new(at.longitude, at.latitude);
        let east = Haversine.distance(centre, Point::new(rect.max().x, at.latitude));
        let north = Haversine.distance(centre, Point::new(at.longitude, rect.max().y));
        assert!((9_900.0..10_100.0).contains(&east), "{east}");
        assert!((9_900.0..10_100.0).contains(&north), "{north}");
        let pole = around(
            Coordinate {
                latitude: 90.0,
                longitude: 0.0,
            },
            1_000.0,
        );
        assert!((pole.width() - 360.0).abs() < 1e-9);
    }
}
