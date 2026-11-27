//! The planned adventure of a tracked track, pure. The match needs a planned start point within
//! 5 km of the first point of the recording and a start date within 3 days of its first day.

use jiff::civil::Date;

use super::stats::distance;
use crate::model::{Adventure, Coordinate, Status, TrackKind};

/// The farthest start point of a match, in metres.
const NEAR_START_M: f64 = 5000.0;

/// The most days between the planned start date and the first day of the recording.
const NEAR_DAYS: i32 = 3;

/// The planned adventure with the closest date, then the closest start. `None` without a match.
pub(super) fn planned_match(
    adventures: &[Adventure],
    start: Coordinate,
    date: Date,
) -> Option<&Adventure> {
    adventures
        .iter()
        .filter(|adventure| adventure.status == Status::Planned)
        .filter_map(|adventure| {
            let planned = adventure.track(TrackKind::Planned)?;
            let days = adventure.start_date?.until(date).ok()?.get_days().abs();
            let way = distance(planned.stats.start, start);
            (days <= NEAR_DAYS && way <= NEAR_START_M).then_some((days, way, adventure))
        })
        .min_by(|(days, way, _), (other_days, other_way, _)| {
            days.cmp(other_days).then(way.total_cmp(other_way))
        })
        .map(|(_, _, adventure)| adventure)
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;
    use crate::model::{AdventureId, Stats, Track};

    fn at(latitude: f64, longitude: f64) -> Coordinate {
        Coordinate {
            latitude,
            longitude,
        }
    }

    /// A planned adventure with a planned track that starts at `start`.
    fn planned(id: i64, start: Coordinate, start_date: Option<Date>) -> Adventure {
        Adventure {
            id: AdventureId(id),
            name: format!("Trip {id}"),
            status: Status::Planned,
            start_date,
            end_date: None,
            region: None,
            notes: String::new(),
            post_notes: String::new(),
            links: Vec::new(),
            outdooractive_url: None,
            map_layer: crate::model::MapLayer::default(),
            list_id: None,
            tracks: vec![Track {
                kind: TrackKind::Planned,
                file_names: vec!["trip.gpx".to_owned()],
                areas: Vec::new(),
                area_marks: Vec::new(),
                pois: Vec::new(),
                stats: Stats {
                    distance_m: 1000,
                    ascent_m: 0,
                    descent_m: 0,
                    lowest_m: None,
                    highest_m: None,
                    total_s: None,
                    moving_s: None,
                    start,
                    end: start,
                    south_west: start,
                    north_east: start,
                },
            }],
        }
    }

    #[test]
    fn a_planned_start_near_in_place_and_time_matches() {
        let start = at(50.9, 10.3);
        let adventures = [planned(1, at(50.92, 10.3), Some(date(2026, 5, 18)))];
        let found = planned_match(&adventures, start, date(2026, 5, 20)).unwrap();
        assert_eq!(found.id, AdventureId(1));
    }

    #[test]
    fn a_far_start_a_far_date_and_no_date_do_not_match() {
        let start = at(50.9, 10.3);
        let adventures = [
            planned(1, at(51.0, 10.3), Some(date(2026, 5, 18))),
            planned(2, start, Some(date(2026, 5, 10))),
            planned(3, start, None),
        ];
        assert!(planned_match(&adventures, start, date(2026, 5, 18)).is_none());
    }

    #[test]
    fn a_done_adventure_and_one_without_a_planned_track_do_not_match() {
        let start = at(50.9, 10.3);
        let mut done = planned(1, start, Some(date(2026, 5, 18)));
        done.status = Status::Done;
        let mut empty = planned(2, start, Some(date(2026, 5, 18)));
        empty.tracks.clear();
        assert!(planned_match(&[done, empty], start, date(2026, 5, 18)).is_none());
    }

    #[test]
    fn the_closest_date_wins_then_the_closest_start() {
        let start = at(50.9, 10.3);
        let adventures = [
            planned(1, start, Some(date(2026, 5, 16))),
            planned(2, at(50.91, 10.3), Some(date(2026, 5, 18))),
            planned(3, start, Some(date(2026, 5, 18))),
        ];
        let found = planned_match(&adventures, start, date(2026, 5, 18)).unwrap();
        assert_eq!(found.id, AdventureId(3));
    }
}
