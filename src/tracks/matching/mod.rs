//! The planned adventure of a tracked track, and the share of the recording on a plan, pure. The
//! match needs a start date within 3 days of the first day of the recording, a first point of the
//! recording within 5 km of the planned line, and a recording that follows the plan. Each part of
//! a trip in parts has its own start date, and a first day inside a part counts as its start date.

use std::collections::HashMap;

use jiff::civil::Date;
use tuilibr::cells;

use super::stats::distance;
use crate::{
    areas::corridor::{self, off_segment, plane},
    model::{Adventure, Coordinate, TrackKind},
};

/// The farthest distance of the first point of the recording from the planned line, in metres.
/// The recording of day 3 of a tour starts far from the start of the plan, and a trip can start
/// at another station. In the survey of 2026-12-09, 21 of 35 recordings on a plan started more
/// than 5 km from its start.
const NEAR_START_M: f64 = 5000.0;

/// The most days between the planned start date and the first day of the recording.
const NEAR_DAYS: i32 = 3;

/// The farthest distance of a point from the other track that still counts as the same way, in
/// metres. It allows for the error of the GPS and a short detour.
pub(super) const NEAR_LINE_M: f64 = 200.0;

/// The least share of the points of the recording within `NEAR_LINE_M` of the plan. A plan
/// "Tharandt v2" and a tour on another way had the same start, the same end and the same day, but
/// only 26 % of the recording lay within 200 m of the plan (2026-11-27). A recording of the plan
/// gets near 100 %. The share of the plan does not count, because the recording of one day of a
/// plan of several days covers only a part of it.
const LEAST_SHARE: f64 = 0.5;

/// The fewest days between `date` and a range of `adventure`. A day inside a range is 0 days
/// off, so a recording of day 6 of a 10-day trip matches it. A day after a range counts from its
/// last day, so a tour one day late still matches. `None` without a date.
fn days_off(adventure: &Adventure, date: Date) -> Option<i32> {
    adventure
        .ranges()
        .into_iter()
        .filter_map(|(first, last)| {
            if (first..=last).contains(&date) {
                return Some(0);
            }
            let nearest = if date > last { last } else { first };
            Some(nearest.until(date).ok()?.get_days().abs())
        })
        .min()
}

/// The adventure with a planned track with the closest date, then the closest start, whose
/// planned line `same_way` accepts. The status does not count: the import of day 1 of a tour sets
/// the status done, and day 2 must still match. The date window and the need for a planned track
/// keep old trips out. The date filters first, so `same_way` reads only the plans of these days.
/// `None` without a match.
pub(super) fn planned_match(
    adventures: &[Adventure],
    start: Coordinate,
    date: Date,
    mut same_way: impl FnMut(&Adventure) -> bool,
) -> Option<&Adventure> {
    let mut near: Vec<_> = adventures
        .iter()
        .filter_map(|adventure| {
            let planned = adventure.track(TrackKind::Planned)?;
            let days = days_off(adventure, date)?;
            let way = distance(planned.stats.start, start);
            (days <= NEAR_DAYS).then_some((days, way, adventure))
        })
        .collect();
    near.sort_by(|(days, way, _), (other_days, other_way, _)| {
        days.cmp(other_days).then(way.total_cmp(other_way))
    });
    near.into_iter()
        .map(|(_, _, adventure)| adventure)
        .find(|adventure| same_way(adventure))
}

/// `true` when the recording starts near the planned line and follows the plan closely enough to
/// be its trip.
pub(super) fn same_way(recording: &[Vec<Coordinate>], planned: &[Vec<Coordinate>]) -> bool {
    starts_near(recording, planned) && share_near(recording, planned) >= LEAST_SHARE
}

/// `true` when the first point of `recording` lies within `NEAR_START_M` of a segment of `lines`.
fn starts_near(recording: &[Vec<Coordinate>], lines: &[Vec<Coordinate>]) -> bool {
    let Some(first) = recording.iter().flatten().next() else {
        return false;
    };
    let start = plane(*first, first.latitude);
    planar_lines(lines, *first)
        .iter()
        .any(|line| match line.as_slice() {
            [only] => off_segment(start, *only, *only) <= NEAR_START_M,
            _ => line
                .windows(2)
                .any(|step| off_segment(start, step[0], step[1]) <= NEAR_START_M),
        })
}

/// Each line in the plane at the latitude of `reference`, in one piece across the antimeridian
/// and within 180° of `reference`.
fn planar_lines(lines: &[Vec<Coordinate>], reference: Coordinate) -> Vec<Vec<Planar>> {
    lines
        .iter()
        .map(|line| {
            let line = corridor::unwrapped(line);
            let shift = line.first().map_or(0.0, |start| {
                corridor::near(start.longitude, reference.longitude) - start.longitude
            });
            line.iter()
                .map(|point| {
                    let longitude = point.longitude + shift;
                    plane(
                        Coordinate {
                            longitude,
                            ..*point
                        },
                        reference.latitude,
                    )
                })
                .collect()
        })
        .collect()
}

/// The share in whole percent, for a question.
pub(super) fn percent(share: f64) -> u32 {
    cells::round_to_u32(share * 100.0)
}

/// The share of the points of `points` within `NEAR_LINE_M` of a segment of `lines`. 0 without
/// points. For a recording on a plan, a detour lowers it, and a plan of several days with the
/// recording of one day keeps it high.
pub(super) fn share_near(points: &[Vec<Coordinate>], lines: &[Vec<Coordinate>]) -> f64 {
    let Some(first) = points.iter().flatten().next() else {
        return 0.0;
    };
    let latitude = first.latitude;
    let grid = Grid::of(lines, *first);
    let (mut near, mut all) = (0_u32, 0_u32);
    for point in points.iter().flatten() {
        all += 1;
        // Within 180° of the first point, so a trip across the antimeridian stays in one piece.
        let longitude = corridor::near(point.longitude, first.longitude);
        if grid.near(plane(
            Coordinate {
                longitude,
                ..*point
            },
            latitude,
        )) {
            near += 1;
        }
    }
    f64::from(near) / f64::from(all)
}

/// A position in the plane of `plane`, in metres.
type Planar = (f64, f64);

/// The segments of the lines in square cells of `NEAR_LINE_M`, so a point compares only with
/// the segments that pass close to it.
struct Grid {
    segments: Vec<(Planar, Planar)>,
    cells: HashMap<(i64, i64), Vec<usize>>,
}

impl Grid {
    /// Each segment goes into each cell that a step of at most one cell along it touches. A line
    /// of one point is a segment of length 0. Each line stays in one piece across the
    /// antimeridian and lies within 180° of `reference`, in the plane at its latitude.
    fn of(lines: &[Vec<Coordinate>], reference: Coordinate) -> Self {
        let mut grid = Self {
            segments: Vec::new(),
            cells: HashMap::new(),
        };
        for planar in planar_lines(lines, reference) {
            match planar.as_slice() {
                [] => {}
                [only] => grid.add(*only, *only),
                _ => {
                    for step in planar.windows(2) {
                        grid.add(step[0], step[1]);
                    }
                }
            }
        }
        grid
    }

    /// Adds a segment to the cells of its samples, one sample at most one cell from the next.
    fn add(&mut self, from: Planar, to: Planar) {
        let index = self.segments.len();
        self.segments.push((from, to));
        let length = (to.0 - from.0).hypot(to.1 - from.1);
        let steps = cells::round_to_u32((length / NEAR_LINE_M).ceil()).max(1);
        for step in 0..=steps {
            let share = f64::from(step) / f64::from(steps);
            let sample = (
                share.mul_add(to.0 - from.0, from.0),
                share.mul_add(to.1 - from.1, from.1),
            );
            let members = self.cells.entry(cell(sample)).or_default();
            if members.last() != Some(&index) {
                members.push(index);
            }
        }
    }

    /// `true` if a segment lies within `NEAR_LINE_M` of `point`. The foot of the point on a
    /// segment lies within half a cell of a sample, so the point lies within 2 cells of it.
    fn near(&self, point: Planar) -> bool {
        let (column, row) = cell(point);
        (column - 2..=column + 2)
            .flat_map(|x| (row - 2..=row + 2).map(move |y| (x, y)))
            .filter_map(|key| self.cells.get(&key))
            .flatten()
            .any(|&index| {
                let (from, to) = self.segments[index];
                off_segment(point, from, to) <= NEAR_LINE_M
            })
    }
}

/// The cell of a position.
fn cell(point: Planar) -> (i64, i64) {
    let index = |value: f64| cells::trunc_to_i64((value / NEAR_LINE_M).floor());
    (index(point.0), index(point.1))
}

#[cfg(test)]
mod tests;
