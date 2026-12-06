//! The shape of a track for the Routes tab: its lines for the map and its elevation over the
//! distance for the profile. The session makes it one time from the GPX file of the store.

use super::{Point, stats::distance};
use crate::model::{Coordinate, TrackKind};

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
        let series = along(segments, |point| point.coordinate)
            .filter_map(|(point, metres)| point.elevation.map(|elevation| (metres, elevation)))
            .collect();
        Self {
            lines: super::lines(segments),
            series,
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
