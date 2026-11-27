//! The share of the recording on the plan in the merge question, for each kept planned track.

use super::{super::overlaps, Bench, draft};
use crate::{
    model::TrackKind,
    tracks::merge::{Overlaps, question},
};

#[test]
fn a_tour_on_another_way_shows_a_low_share() {
    let bench = Bench::new();
    bench.save(
        "Ridge",
        &draft("planned.gpx", TrackKind::Planned, "ridge.gpx"),
    );
    bench.save(
        "Detour",
        &draft("tracked_detour.gpx", TrackKind::Tracked, "detour.gpx"),
    );
    let (result, output) = bench.run("Detour", "Ridge", "n\n");
    result.unwrap();
    assert_eq!(
        output,
        "Merge \"Detour\" into \"Ridge\"? \"Detour\" goes away. Within 200 m, the recording lies \
         22 % on the plan. [y/N] Nothing merged.\n"
    );
}

#[test]
fn two_planned_tracks_without_a_recording_show_no_share() {
    let bench = Bench::new();
    let planned = draft("planned.gpx", TrackKind::Planned, "ridge.gpx");
    bench.save("Ridge", &planned);
    bench.save("Copy", &planned);
    let adventures = bench.adventures();
    let found = overlaps(&bench.store, &adventures[1], &adventures[0]).unwrap();
    assert_eq!(found, Overlaps::default());
    assert_eq!(
        question("Copy", "Ridge", true, found),
        "Merge \"Copy\" into \"Ridge\"? \"Copy\" goes away."
    );
}

#[test]
fn both_tracked_tracks_count_on_the_planned_track() {
    let bench = Bench::new();
    bench.save(
        "Ridge",
        &draft("planned.gpx", TrackKind::Planned, "ridge.gpx"),
    );
    bench.save(
        "Ridge",
        &draft("tracked_day1.gpx", TrackKind::Tracked, "day1.gpx"),
    );
    bench.save(
        "Day 2",
        &draft("tracked_day2.gpx", TrackKind::Tracked, "day2.gpx"),
    );
    let adventures = bench.adventures();
    let found = overlaps(&bench.store, &adventures[1], &adventures[0]).unwrap();
    assert!(
        found.keep_into.is_some_and(|percent| percent >= 50),
        "{found:?}"
    );
    assert_eq!(found.keep_from, None);
}

#[test]
fn with_two_planned_tracks_the_question_names_the_share_of_each_choice() {
    let bench = Bench::new();
    bench.save(
        "Ridge",
        &draft("planned.gpx", TrackKind::Planned, "ridge.gpx"),
    );
    // "Tour" has the detour as its plan and as its recording.
    bench.save(
        "Tour",
        &draft("tracked_detour.gpx", TrackKind::Planned, "tour.gpx"),
    );
    bench.save(
        "Tour",
        &draft("tracked_detour.gpx", TrackKind::Tracked, "tour.gpx"),
    );
    let adventures = bench.adventures();
    let found = overlaps(&bench.store, &adventures[1], &adventures[0]).unwrap();
    assert_eq!(
        found,
        Overlaps {
            keep_into: Some(22),
            keep_from: None,
        }
    );
    let (result, output) = bench.run("Tour", "Ridge", "n\n");
    result.unwrap();
    assert!(
        output.contains(
            "goes away. Within 200 m, the recording lies 22 % on the plan of \"Ridge\". [y/N]"
        ),
        "{output}"
    );
    // Both plans have a recording: the question names both shares.
    let both = Overlaps {
        keep_into: Some(22),
        keep_from: Some(100),
    };
    assert_eq!(
        question("Tour", "Ridge", true, both),
        "Merge \"Tour\" into \"Ridge\"? \"Tour\" goes away. Within 200 m, the recording lies 22 % \
         on the plan of \"Ridge\" and 100 % on the plan of \"Tour\"."
    );
}

#[test]
fn the_plan_of_from_pairs_with_the_recording_of_into() {
    let bench = Bench::new();
    bench.save(
        "Ridge",
        &draft("planned.gpx", TrackKind::Planned, "ridge.gpx"),
    );
    bench.save(
        "Ridge",
        &draft("tracked_detour.gpx", TrackKind::Tracked, "detour.gpx"),
    );
    bench.save(
        "Tour",
        &draft("tracked_detour.gpx", TrackKind::Planned, "tour.gpx"),
    );
    let adventures = bench.adventures();
    let found = overlaps(&bench.store, &adventures[1], &adventures[0]).unwrap();
    assert_eq!(
        found,
        Overlaps {
            keep_into: None,
            keep_from: Some(100),
        }
    );
}

#[test]
fn an_unreadable_plan_leaves_the_question_without_a_share() {
    let bench = Bench::new();
    let mut broken = draft("planned.gpx", TrackKind::Planned, "ridge.gpx");
    broken.gpx = b"not a gpx file".to_vec();
    bench.save("Ridge", &broken);
    bench.save(
        "Day 1",
        &draft("tracked_day1.gpx", TrackKind::Tracked, "day1.gpx"),
    );
    let (result, output) = bench.run("Day 1", "Ridge", "n\n");
    result.unwrap();
    assert_eq!(
        output,
        "Merge \"Day 1\" into \"Ridge\"? \"Day 1\" goes away. [y/N] Nothing merged.\n"
    );
}
