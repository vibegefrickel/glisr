//! The tests of the match and of the share of the recording on the plan.

use jiff::civil::date;

use super::*;
use crate::model::{AdventureId, Stats, Status, Track};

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
        parts: Vec::new(),
        region: None,
        notes: String::new(),
        post_notes: String::new(),
        links: Vec::new(),
        outdooractive_url: None,
        map_layer: crate::model::MapLayer::default(),
        activity: crate::model::Activity::default(),
        group: false,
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
    let found = planned_match(&adventures, start, date(2026, 5, 20), |_| true).unwrap();
    assert_eq!(found.id, AdventureId(1));
}

#[test]
fn a_far_date_and_no_date_do_not_match_and_a_far_start_goes_to_the_line() {
    let start = at(50.9, 10.3);
    let adventures = [
        planned(2, start, Some(date(2026, 5, 10))),
        planned(3, start, None),
    ];
    assert!(planned_match(&adventures, start, date(2026, 5, 18), |_| true).is_none());
    // A start 11 km from the start of the plan passes to `same_way`, which reads the line.
    let far = [planned(1, at(51.0, 10.3), Some(date(2026, 5, 18)))];
    assert!(planned_match(&far, start, date(2026, 5, 18), |_| true).is_some());
    assert!(planned_match(&far, start, date(2026, 5, 18), |_| false).is_none());
}

#[test]
fn a_later_day_on_the_plan_matches_and_a_start_far_from_the_line_does_not() {
    // The plan runs 300 points (about 21 km) to the east. Day 2 starts 14 km from its start.
    let plan = vec![east(50.9, 300)];
    let day_two: Vec<Coordinate> = east(50.9, 300).into_iter().skip(200).collect();
    assert!(same_way(std::slice::from_ref(&day_two), &plan));
    // The same way, but the recording starts 5.5 km north of the line (0.05° of latitude).
    let mut away = vec![at(50.95, 10.5)];
    away.extend(day_two.iter().copied().cycle().take(day_two.len() * 20));
    assert!(share_near(&[away.clone()], &plan) > 0.9);
    assert!(!same_way(&[away], &plan));
    // A plan of one point counts as a segment of length 0.
    assert!(!same_way(&[vec![at(50.9, 10.3)]], &[vec![at(50.92, 10.3)]]));
    assert!(starts_near(
        &[vec![at(50.9, 10.3)]],
        &[vec![at(50.92, 10.3)]]
    ));
    assert!(!starts_near(&[], &plan));
}

#[test]
fn an_old_done_adventure_and_one_without_a_planned_track_do_not_match() {
    let start = at(50.9, 10.3);
    let mut done = planned(1, start, Some(date(2025, 5, 18)));
    done.status = Status::Done;
    let mut empty = planned(2, start, Some(date(2026, 5, 18)));
    empty.tracks.clear();
    assert!(planned_match(&[done, empty], start, date(2026, 5, 18), |_| true).is_none());
}

#[test]
fn a_done_adventure_with_a_plan_on_the_same_days_matches() {
    // The import of day 1 sets the status done. Day 2 must still find the plan.
    let start = at(50.9, 10.3);
    let mut tour = planned(1, start, Some(date(2026, 5, 18)));
    tour.end_date = Some(date(2026, 5, 20));
    tour.status = Status::Done;
    let adventures = [tour];
    let found = planned_match(&adventures, start, date(2026, 5, 19), |_| true).unwrap();
    assert_eq!(found.id, AdventureId(1));
}

#[test]
fn the_closest_date_wins_then_the_closest_start() {
    let start = at(50.9, 10.3);
    let adventures = [
        planned(1, start, Some(date(2026, 5, 16))),
        planned(2, at(50.91, 10.3), Some(date(2026, 5, 18))),
        planned(3, start, Some(date(2026, 5, 18))),
    ];
    let found = planned_match(&adventures, start, date(2026, 5, 18), |_| true).unwrap();
    assert_eq!(found.id, AdventureId(3));
}

#[test]
fn a_line_that_is_not_the_same_way_passes_to_the_next_match() {
    let start = at(50.9, 10.3);
    let adventures = [
        planned(1, start, Some(date(2026, 5, 18))),
        planned(2, start, Some(date(2026, 5, 19))),
    ];
    let found = planned_match(&adventures, start, date(2026, 5, 18), |adventure| {
        adventure.id != AdventureId(1)
    })
    .unwrap();
    assert_eq!(found.id, AdventureId(2));
    assert!(planned_match(&adventures, start, date(2026, 5, 18), |_| false).is_none());
}

/// A line to the east from 10.3° at `latitude`, one point every 0.001° (about 70 m).
fn east(latitude: f64, points: u32) -> Vec<Coordinate> {
    (0..points)
        .map(|step| at(latitude, 10.3 + f64::from(step) * 0.001))
        .collect()
}

#[test]
fn a_copy_and_a_line_100_m_beside_follow_the_plan_and_300_m_do_not() {
    let line = vec![east(50.9, 50)];
    assert!((share_near(&line, &line) - 1.0).abs() < f64::EPSILON);
    // 0.0009° of latitude is 100 m.
    let beside = vec![east(50.9009, 50)];
    assert!((share_near(&beside, &line) - 1.0).abs() < f64::EPSILON);
    assert!(same_way(&beside, &line));
    // 0.0027° of latitude is 300 m.
    let apart = vec![east(50.9027, 50)];
    assert!(share_near(&apart, &line) < f64::EPSILON);
    assert!(!same_way(&apart, &line));
}

#[test]
fn a_sparse_plan_counts_its_segments_not_only_its_points() {
    // Two points 3.5 km apart, and a recording with a point every 70 m between them.
    let plan = vec![vec![at(50.9, 10.3), at(50.9, 10.35)]];
    let recording = vec![east(50.9005, 51)];
    assert!((share_near(&recording, &plan) - 1.0).abs() < f64::EPSILON);
}

#[test]
fn the_first_day_of_a_plan_of_three_days_follows_the_plan() {
    // The plan runs 150 points to the east, the recording of day 1 the first 50 of them.
    let plan = vec![east(50.9, 150)];
    let day_one = vec![east(50.9002, 50)];
    assert!((share_near(&day_one, &plan) - 1.0).abs() < f64::EPSILON);
    assert!(same_way(&day_one, &plan));
    // The plan has only a third of its points near the recording, which does not count.
    assert!(share_near(&plan, &day_one) < 0.4);
}

#[test]
fn a_detour_lowers_the_share_of_the_recording() {
    // The recording follows the first half of the plan, then turns north.
    let plan = vec![east(50.9, 40)];
    let mut recording = east(50.9, 20);
    recording.extend((1..=20).map(|step| at(50.9 + f64::from(step) * 0.001, 10.319)));
    let share = share_near(&[recording.clone()], &plan);
    assert!(share > 0.5 && share < 0.6, "{share}");
    recording.extend((21..=40).map(|step| at(50.9 + f64::from(step) * 0.001, 10.319)));
    assert!(!same_way(&[recording], &plan));
}

#[test]
fn the_same_start_and_end_on_another_way_is_not_the_same_way() {
    // The plan goes straight to the north-east, the tour first north, then east.
    let plan = vec![
        (0..=20)
            .map(|step| {
                let share = f64::from(step) / 20.0;
                at(50.9 + share * 0.02, 10.3 + share * 0.04)
            })
            .collect::<Vec<_>>(),
    ];
    let mut tour: Vec<Coordinate> = (0..=20)
        .map(|step| at(50.9 + f64::from(step) * 0.001, 10.3))
        .collect();
    tour.extend((1..=20).map(|step| at(50.92, 10.3 + f64::from(step) * 0.002)));
    let share = share_near(&[tour], &plan);
    assert!(share < 0.3, "{share}");
    assert_eq!(percent(share), cells::round_to_u32(share * 100.0));
}

#[test]
fn a_track_without_points_and_a_line_of_one_point() {
    let line = vec![east(50.9, 5)];
    assert!(share_near(&[], &line) < f64::EPSILON);
    assert!(share_near(&line, &[Vec::new()]) < f64::EPSILON);
    let lone = vec![vec![at(50.9, 10.3)]];
    assert!((share_near(&lone, &line) - 1.0).abs() < f64::EPSILON);
    assert!((share_near(&line, &lone) - 0.6).abs() < 1e-9);
}

#[test]
fn the_percent_rounds() {
    assert_eq!(percent(0.264), 26);
    assert_eq!(percent(0.296), 30);
    assert_eq!(percent(1.0), 100);
}

#[test]
fn a_day_inside_the_second_part_matches_and_a_day_in_the_gap_does_not() {
    let start = at(50.9, 10.3);
    let first = (date(2026, 5, 2), date(2026, 5, 3));
    let second = (date(2026, 5, 16), date(2026, 5, 22));
    let adventures = [Adventure {
        end_date: Some(second.1),
        parts: vec![first, second],
        ..planned(1, start, Some(first.0))
    }];
    let found = planned_match(&adventures, start, date(2026, 5, 21), |_| true).unwrap();
    assert_eq!(found.id, AdventureId(1));
    assert!(planned_match(&adventures, start, date(2026, 5, 10), |_| true).is_none());
    assert!(planned_match(&adventures, start, date(2026, 5, 14), |_| true).is_some());
}

#[test]
fn a_day_inside_a_long_trip_of_one_range_matches() {
    let start = at(50.9, 10.3);
    let adventures = [Adventure {
        end_date: Some(date(2026, 5, 10)),
        ..planned(1, start, Some(date(2026, 5, 1)))
    }];
    // Day 6 of the trip is 5 days after its start.
    let found = planned_match(&adventures, start, date(2026, 5, 6), |_| true).unwrap();
    assert_eq!(found.id, AdventureId(1));
}

#[test]
fn a_day_after_a_long_trip_counts_from_its_last_day() {
    let start = at(50.9, 10.3);
    let adventures = [Adventure {
        end_date: Some(date(2026, 5, 10)),
        ..planned(1, start, Some(date(2026, 5, 1)))
    }];
    // A tour one day late records the last day on 11 May.
    assert!(planned_match(&adventures, start, date(2026, 5, 11), |_| true).is_some());
    assert!(planned_match(&adventures, start, date(2026, 5, 13), |_| true).is_some());
    assert!(planned_match(&adventures, start, date(2026, 5, 14), |_| true).is_none());
}

#[test]
fn a_trip_across_the_antimeridian_matches_its_plan_and_no_other_line() {
    // The plan crosses 180° on 50.9° north, and the recording follows it about 50 m north.
    let plan = vec![vec![at(50.9, 179.9), at(50.9, -179.9)]];
    let recording = vec![
        (0..=20)
            .map(|step| {
                let longitude = 179.9 + 0.01 * f64::from(step);
                at(
                    50.9004,
                    if longitude > 180.0 {
                        longitude - 360.0
                    } else {
                        longitude
                    },
                )
            })
            .collect::<Vec<_>>(),
    ];
    assert!((share_near(&recording, &plan) - 1.0).abs() < 1e-9);
    // A point on the same latitude far away is not near the short segment across 180°.
    let far = vec![vec![at(50.9, 10.0)]];
    assert!(share_near(&far, &plan).abs() < 1e-9);
}
