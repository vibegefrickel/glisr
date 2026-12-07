//! The shape of a track for the Routes tab: its lines for the map and its elevation over the
//! distance for the profile. The session makes it one time from the GPX file of the store.

use super::{Point, stats::distance};
use crate::areas::corridor::near;
use crate::model::{Coordinate, TrackKind};

/// What the map and the profile of one track need.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Shape {
    /// The coordinates of each segment.
    pub(crate) lines: Vec<Vec<Coordinate>>,
    /// The distance from the start in metres and the elevation of each point with an elevation.
    /// The gap between two segments adds no distance.
    pub(crate) series: Vec<(f64, f64)>,
    /// The distance from the start in metres of each point of `lines`, in the order of the
    /// points, so the profile cut and the marker need no walk with the distance of each point.
    pub(crate) metres: Vec<f64>,
}

impl Shape {
    /// The shape of the segments of a GPX file.
    pub(crate) fn of(segments: &[Vec<Point>]) -> Self {
        let shape = Self::new(super::lines(segments), Vec::new());
        let series = segments
            .iter()
            .flatten()
            .zip(&shape.metres)
            .filter_map(|(point, &metres)| point.elevation.map(|elevation| (metres, elevation)))
            .collect();
        Self { series, ..shape }
    }

    /// The shape of `lines` with the elevation `series`, so `metres` always matches `lines`.
    pub(crate) fn new(lines: Vec<Vec<Coordinate>>, series: Vec<(f64, f64)>) -> Self {
        let metres = along(&lines, |&point| point)
            .map(|(_, metres)| metres)
            .collect();
        Self {
            lines,
            series,
            metres,
        }
    }
}

/// Each item of `segments` with its distance from the start in metres. The gap between two
/// segments adds no distance. The series of `Shape` and the cut of the profile share this rule.
pub(crate) fn along<'a, T>(
    segments: &'a [Vec<T>],
    coordinate: impl Fn(&T) -> Coordinate + 'a,
) -> impl Iterator<Item = (&'a T, f64)> + 'a {
    segments
        .iter()
        .flat_map(|segment| segment.iter().enumerate())
        .scan((0.0, None), move |(total, previous), (index, item)| {
            let point = coordinate(item);
            if let Some(previous) = previous.filter(|_| index > 0) {
                *total += distance(previous, point);
            }
            *previous = Some(point);
            Some((item, *total))
        })
}

/// The point of `shape` at `metres` from the start, linear between two points. The gap between
/// two segments adds no distance, as in `along`. `None` without a point or beyond the end.
pub(crate) fn point_at(shape: &Shape, metres: f64) -> Option<Coordinate> {
    // The distances never fall, so a binary search finds the first point at or past `metres`.
    let index = shape.metres.partition_point(|&total| total < metres);
    let total = *shape.metres.get(index)?;
    let point = nth_point(&shape.lines, index)?;
    let Some((before, start)) = index
        .checked_sub(1)
        .and_then(|previous| {
            Some((
                nth_point(&shape.lines, previous)?,
                *shape.metres.get(previous)?,
            ))
        })
        .filter(|&(_, start)| total > start)
    else {
        return Some(point);
    };
    let share = (metres - start) / (total - start);
    // The short way across the antimeridian: the map places a longitude past 180.
    let longitude = near(point.longitude, before.longitude);
    Some(Coordinate {
        latitude: before.latitude + (point.latitude - before.latitude) * share,
        longitude: before.longitude + (longitude - before.longitude) * share,
    })
}

/// The point `index` of all the points of `lines`, with one step per segment.
fn nth_point(lines: &[Vec<Coordinate>], mut index: usize) -> Option<Coordinate> {
    for line in lines {
        if let Some(&point) = line.get(index) {
            return Some(point);
        }
        index -= line.len();
    }
    None
}

/// The shapes of the tracks of one adventure. A track that did not load has none, and its
/// error stays here, so the map and the profile can show it.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Shapes {
    pub(crate) planned: Option<Shape>,
    pub(crate) tracked: Option<Shape>,
    pub(crate) planned_error: Option<String>,
    pub(crate) tracked_error: Option<String>,
}

impl Shapes {
    /// The shape of the track of `kind`.
    pub(crate) const fn get(&self, kind: TrackKind) -> Option<&Shape> {
        match kind {
            TrackKind::Planned => self.planned.as_ref(),
            TrackKind::Tracked => self.tracked.as_ref(),
        }
    }

    /// The text of the error of the track of `kind`, if its file did not load.
    pub(crate) fn error(&self, kind: TrackKind) -> Option<&str> {
        match kind {
            TrackKind::Planned => self.planned_error.as_deref(),
            TrackKind::Tracked => self.tracked_error.as_deref(),
        }
    }

    /// Keeps the result of the load of one track: the shape, or the error.
    pub(crate) fn set(&mut self, kind: TrackKind, result: Result<Option<Shape>, String>) {
        let (shape, error) = match kind {
            TrackKind::Planned => (&mut self.planned, &mut self.planned_error),
            TrackKind::Tracked => (&mut self.tracked, &mut self.tracked_error),
        };
        match result {
            Ok(loaded) => (*shape, *error) = (loaded, None),
            Err(text) => (*shape, *error) = (None, Some(text)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The shape of `lines` without elevations.
    fn shaped(lines: Vec<Vec<Coordinate>>) -> Shape {
        Shape::new(lines, Vec::new())
    }

    #[test]
    fn the_point_at_a_distance_lies_between_the_points_around_it() {
        let at = |latitude| Coordinate {
            latitude,
            longitude: 10.0,
        };
        // About 1112 m per 0.01 degree of latitude, and the gap to the second segment adds none.
        let lines = shaped(vec![vec![at(50.0), at(50.01)], vec![at(50.5), at(50.51)]]);
        let start = point_at(&lines, 0.0).unwrap();
        assert!((start.latitude - 50.0).abs() < 1e-9);
        let middle = point_at(&lines, 556.0).unwrap();
        assert!((middle.latitude - 50.005).abs() < 1e-4, "{middle:?}");
        let second = point_at(&lines, 1112.0 + 556.0).unwrap();
        assert!((second.latitude - 50.505).abs() < 1e-3, "{second:?}");
        assert_eq!(point_at(&lines, 5000.0), None);
        assert_eq!(point_at(&Shape::default(), 0.0), None);
        // Across the antimeridian, the middle lies at 180 and not at 0.
        let across = vec![vec![
            Coordinate {
                latitude: 50.9,
                longitude: 179.99,
            },
            Coordinate {
                latitude: 50.9,
                longitude: -179.99,
            },
        ]];
        let length = distance(across[0][0], across[0][1]);
        let middle = point_at(&shaped(across), length / 2.0).unwrap();
        assert!((middle.longitude - 180.0).abs() < 1e-6, "{middle:?}");
    }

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
