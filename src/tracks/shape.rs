//! The shape of a track for the Routes tab: its lines for the map and its elevation over the
//! distance for the profile. The session makes it one time from the GPX file of the store.

use super::{Point, stats::distance};
use crate::model::Coordinate;

/// What the map and the profile of one track need.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Shape {
    /// The coordinates of each segment.
    pub(crate) lines: Vec<Vec<Coordinate>>,
    /// The distance from the start in metres and the elevation of each point with an elevation.
    /// The gap between two segments adds no distance.
    pub(crate) series: Vec<(f64, f64)>,
}

impl Shape {
    /// The shape of the segments of a GPX file.
    pub(crate) fn of(segments: &[Vec<Point>]) -> Self {
        let mut along = 0.0;
        let mut series = Vec::new();
        for segment in segments {
            let mut previous: Option<Coordinate> = None;
            for point in segment {
                if let Some(previous) = previous {
                    along += distance(previous, point.coordinate);
                }
                previous = Some(point.coordinate);
                if let Some(elevation) = point.elevation {
                    series.push((along, elevation));
                }
            }
        }
        Self {
            lines: segments
                .iter()
                .map(|segment| segment.iter().map(|point| point.coordinate).collect())
                .collect(),
            series,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(latitude: f64, elevation: Option<f64>) -> Point {
        Point {
            coordinate: Coordinate {
                latitude,
                longitude: 10.0,
            },
            elevation,
            time: None,
        }
    }

    #[test]
    fn the_series_counts_the_distance_within_the_segments_only() {
        let segments = vec![
            vec![
                point(50.0, Some(300.0)),
                point(50.01, None),
                point(50.02, Some(320.0)),
            ],
            vec![point(51.0, Some(400.0)), point(51.01, Some(410.0))],
        ];
        let shape = Shape::of(&segments);
        assert_eq!(shape.lines.len(), 2);
        assert_eq!(shape.lines[0].len(), 3);
        let distances: Vec<u32> = shape
            .series
            .iter()
            .map(|&(along, _)| {
                tuilibr::cells::trunc_to_i64(along.round())
                    .try_into()
                    .unwrap()
            })
            .collect();
        assert_eq!(distances, [0, 2224, 2224, 3336]);
        assert_eq!(shape.series[1].1, 320.0);
    }
}
