//! `glisr route merge` on a store below a tempdir: the questions, the tracks, the links, the
//! dates and the errors.

use jiff::{Timestamp, civil::date, tz::TimeZone};

use super::{Bench, draft, file, stats};
use crate::model::{KeepPlanned, Status, TrackKind};

const PLANNED: TrackKind = TrackKind::Planned;
const TRACKED: TrackKind = TrackKind::Tracked;

#[test]
fn no_to_the_question_merges_nothing() {
    let bench = Bench::new();
    bench.save("Ridge", &draft("planned.gpx", PLANNED, "ridge.gpx"));
    bench.save("Day 1", &draft("tracked_day1.gpx", TRACKED, "day1.gpx"));
    let before = bench.adventures();
    for typed in ["n\n", "\n", ""] {
        let (result, output) = bench.run("Day 1", "Ridge", typed);
        result.unwrap();
        assert_eq!(
            output,
            "Merge \"Day 1\" into \"Ridge\"? \"Day 1\" goes away. Within 200 m, the \
             recording lies 100 % on the plan. [y/N] Nothing merged.\n"
        );
    }
    assert_eq!(bench.adventures(), before);
}

#[test]
fn a_track_that_only_from_has_moves_as_it_is() {
    let bench = Bench::new();
    let ridge = bench.save("Ridge", &draft("planned.gpx", PLANNED, "ridge.gpx"));
    let tracked = draft("tracked_day1.gpx", TRACKED, "day1.gpx");
    bench.save("Day 1", &tracked);
    let (result, output) = bench.run("day 1", &ridge.0.to_string(), "y\n");
    result.unwrap();
    let adventures = bench.adventures();
    assert_eq!(adventures.len(), 1);
    let merged = &adventures[0];
    assert_eq!((merged.id, merged.name.as_str()), (ridge, "Ridge"));
    assert_eq!(merged.status, Status::Done);
    assert_eq!(
        (merged.start_date, merged.end_date),
        (Some(date(2026, 5, 18)), Some(date(2026, 5, 18)))
    );
    let moved = merged.track(TRACKED).unwrap();
    assert_eq!(moved.file_names, ["day1.gpx"]);
    assert_eq!(moved.stats, tracked.stats);
    let stored = bench.store.track_file(ridge, TRACKED).unwrap().unwrap();
    assert_eq!(stored, tracked.gpx);
    let planned = merged.track(PLANNED).unwrap();
    assert_eq!(
        output,
        format!(
            "Merge \"Day 1\" into \"Ridge\"? \"Day 1\" goes away. Within 200 m, the \
             recording lies 100 % on the plan. [y/N] Merged \"Day 1\" into the adventure {} \"Ridge\".\n  \
             planned: {}\n  tracked: {}\n",
            ridge.0,
            crate::tracks::summary(&planned.stats),
            crate::tracks::summary(&moved.stats)
        )
    );
}

#[test]
fn both_planned_keep_the_track_of_into_by_default() {
    let bench = Bench::new();
    let north = bench.save("North", &draft("planned.gpx", PLANNED, "north.gpx"));
    bench.save("South", &draft("planned.gpx", PLANNED, "south.gpx"));
    let (result, output) = bench.run("South", "North", "y\n\n");
    result.unwrap();
    assert!(output.contains(
        "Both have a planned track. Keep the one of \"South\" instead of \"North\"? [y/N] "
    ));
    let merged = bench.adventure(north);
    assert_eq!(merged.track(PLANNED).unwrap().file_names, ["north.gpx"]);
    assert_eq!(bench.adventures().len(), 1);
}

#[test]
fn both_planned_keep_the_track_of_from_after_y() {
    let bench = Bench::new();
    let north = bench.save("North", &draft("planned.gpx", PLANNED, "north.gpx"));
    bench.save("South", &draft("planned.gpx", PLANNED, "south.gpx"));
    let (result, _output) = bench.run("South", "North", "y\nY\n");
    result.unwrap();
    let merged = bench.adventure(north);
    assert_eq!(merged.tracks.len(), 1);
    assert_eq!(merged.track(PLANNED).unwrap().file_names, ["south.gpx"]);
}

#[test]
fn both_tracked_join_their_segments_and_their_file_names() {
    let bench = Bench::new();
    let day2 = bench.save("Day 2", &draft("tracked_day2.gpx", TRACKED, "day2.gpx"));
    bench.save("Day 1", &draft("tracked_day1.gpx", TRACKED, "day1.gpx"));
    let (result, output) = bench.run("Day 1", "Day 2", "y\n");
    result.unwrap();
    assert!(!output.contains("planned track"));
    let merged = bench.adventure(day2);
    let joined = merged.track(TRACKED).unwrap();
    assert_eq!(joined.file_names, ["day2.gpx", "day1.gpx"]);
    let stored = bench.store.track_file(day2, TRACKED).unwrap().unwrap();
    let segments = file::segments(&file::read(&stored).unwrap());
    assert_eq!(segments.len(), 2);
    let first_time = |segment: &Vec<crate::tracks::Point>| segment[0].time.unwrap();
    assert_eq!(
        first_time(&segments[0]),
        "2026-05-18T07:00:00Z".parse::<Timestamp>().unwrap()
    );
    assert!(first_time(&segments[0]) < first_time(&segments[1]));
    assert_eq!(joined.stats, stats::of_segments(&segments, true).unwrap());
    assert!(joined.stats.total_s.is_some());
    assert_eq!(
        (merged.start_date, merged.end_date),
        (Some(date(2026, 5, 18)), Some(date(2026, 5, 19)))
    );
    assert_eq!(merged.status, Status::Done);
}

#[test]
fn both_tracked_with_a_gap_keep_two_parts() {
    let bench = Bench::new();
    let second = bench.save(
        "Second",
        &draft("tracked_weekend2.gpx", TRACKED, "second.gpx"),
    );
    bench.save(
        "First",
        &draft("tracked_weekend1.gpx", TRACKED, "first.gpx"),
    );
    let (result, _) = bench.run("First", "Second", "y\n");
    result.unwrap();
    let may = |day| date(2026, 5, day);
    assert_eq!(
        bench.adventure(second).ranges(),
        [(may(2), may(3)), (may(16), may(17))]
    );
}

#[test]
fn the_links_of_from_follow_the_links_of_into_one_time_per_url() {
    let bench = Bench::new();
    let mut north = draft("planned.gpx", PLANNED, "north.gpx");
    north.link = Some("https://www.outdooractive.com/r/1".to_owned());
    let north_id = bench.save("North", &north);
    let mut south = draft("planned.gpx", PLANNED, "south.gpx");
    south.link = Some("https://www.outdooractive.com/r/2".to_owned());
    bench.save("South", &south);
    let mut recording = draft("tracked_day1.gpx", TRACKED, "day1.gpx");
    recording.link = Some("https://www.outdooractive.com/r/1".to_owned());
    bench.save("South", &recording);
    let (result, _output) = bench.run("South", "North", "y\nn\n");
    result.unwrap();
    let merged = bench.adventure(north_id);
    let links: Vec<(&str, &str, u32)> = merged
        .links
        .iter()
        .map(|link| (link.label.as_str(), link.url.as_str(), link.position))
        .collect();
    assert_eq!(
        links,
        [
            (
                "Outdooractive planned",
                "https://www.outdooractive.com/r/1",
                0
            ),
            (
                "Outdooractive planned",
                "https://www.outdooractive.com/r/2",
                1
            ),
        ]
    );
    assert_eq!(merged.track(TRACKED).unwrap().file_names, ["day1.gpx"]);
}

#[test]
fn the_merge_of_the_tui_needs_no_questions() {
    let bench = Bench::new();
    let north = bench.save("North", &draft("planned.gpx", PLANNED, "north.gpx"));
    bench.save("South", &draft("planned.gpx", PLANNED, "south.gpx"));
    let adventures = bench.adventures();
    let (into, from) = (&adventures[0], &adventures[1]);
    assert!(super::super::both_planned(from, into));
    let mut empty = into.clone();
    empty.tracks.clear();
    assert!(!super::super::both_planned(from, &empty));
    let id =
        super::super::merge(&bench.store, from, into, KeepPlanned::From, &TimeZone::UTC).unwrap();
    assert_eq!(id, north);
    let merged = bench.adventure(north);
    assert_eq!(merged.track(PLANNED).unwrap().file_names, ["south.gpx"]);
}

#[test]
fn an_adventure_cannot_merge_into_itself() {
    let bench = Bench::new();
    let ridge = bench.save("Ridge", &draft("planned.gpx", PLANNED, "ridge.gpx"));
    let (result, output) = bench.run("Ridge", &ridge.0.to_string(), "y\n");
    let error = result.unwrap_err().to_string();
    assert!(error.contains("cannot merge into itself"), "{error}");
    assert!(output.is_empty());
    assert_eq!(bench.adventures().len(), 1);
}

#[test]
fn an_unknown_adventure_is_an_error() {
    let bench = Bench::new();
    bench.save("Ridge", &draft("planned.gpx", PLANNED, "ridge.gpx"));
    for (from, into) in [("Nowhere", "Ridge"), ("Ridge", "42")] {
        let (result, output) = bench.run(from, into, "y\n");
        let error = result.unwrap_err().to_string();
        assert!(error.contains("no adventure is named"), "{error}");
        assert!(output.is_empty());
    }
    assert_eq!(bench.adventures().len(), 1);
}

#[test]
fn the_transport_of_into_stays_and_the_transport_of_from_loses_its_link() {
    let bench = Bench::new();
    let ridge = bench.save("Ridge", &draft("planned.gpx", PLANNED, "ridge.gpx"));
    let day = bench.save("Day 1", &draft("tracked_day1.gpx", TRACKED, "day1.gpx"));
    let trip = |departure: &str| crate::model::TripDraft {
        neighbours: crate::model::Neighbours::default(),
        origin: "Ashford".to_owned(),
        destination: "Fernhill".to_owned(),
        itinerary: crate::model::Itinerary {
            departure: departure.parse().unwrap(),
            arrival: departure.parse().unwrap(),
            transfers: 0,
            legs: Vec::new(),
        },
        json: "{}".to_owned(),
    };
    bench
        .store
        .save_transport(&trip("2026-05-18T05:00:00Z"), Some(ridge.into()))
        .unwrap();
    let alone = bench
        .store
        .save_transport(&trip("2026-05-18T09:00:00Z"), Some(day.into()))
        .unwrap();
    bench
        .store
        .save_way_back(alone, &trip("2026-05-19T15:00:00Z"))
        .unwrap();
    bench.run("Day 1", "Ridge", "y\n").0.unwrap();
    let transports: Vec<(_, Timestamp, bool)> = bench
        .store
        .transports()
        .unwrap()
        .into_iter()
        .map(|transport| {
            let departure = transport.there.itinerary.departure;
            (transport.adventure, departure, transport.back.is_some())
        })
        .collect();
    assert_eq!(
        transports,
        [
            (Some(ridge), "2026-05-18T05:00:00Z".parse().unwrap(), false),
            (None, "2026-05-18T09:00:00Z".parse().unwrap(), true),
        ]
    );
}

#[test]
fn a_closed_output_fails_after_the_merge_is_stored() {
    let bench = Bench::new();
    bench.save("Ridge", &draft("planned.gpx", PLANNED, "ridge.gpx"));
    bench.save("Day 1", &draft("tracked_day1.gpx", TRACKED, "day1.gpx"));
    let error = super::super::run(
        &bench.store,
        "Day 1",
        "Ridge",
        &TimeZone::UTC,
        &mut &b"y\n"[..],
        &mut crate::test_support::FailingWriter("Merged"),
    )
    .unwrap_err();
    assert!(
        error.to_string().contains("the output is closed"),
        "{error}"
    );
    let names: Vec<_> = bench.adventures().into_iter().map(|a| a.name).collect();
    assert_eq!(names, ["Ridge"]);
}

#[test]
fn a_segment_that_into_has_already_joins_one_time() {
    let bench = Bench::new();
    bench.save("Day 2", &draft("tracked_day2.gpx", TRACKED, "day2.gpx"));
    bench.save("Again", &draft("tracked_day2.gpx", TRACKED, "day2.gpx"));
    bench.save("Day 1", &draft("tracked_day1.gpx", TRACKED, "day1.gpx"));
    bench.save("Days", &draft("tracked_days.gpx", TRACKED, "days.gpx"));
    // planned.gpx has no times, so only the file names tell a known segment.
    bench.save("Route", &draft("planned.gpx", TRACKED, "route.gpx"));
    bench.save("Route again", &draft("planned.gpx", TRACKED, "route.gpx"));
    bench.save(
        "Day 2 alone",
        &draft("tracked_day2.gpx", TRACKED, "day2.gpx"),
    );
    let mut mixed = draft("planned.gpx", TRACKED, "day1.gpx");
    mixed.file_names.push("day2.gpx".to_owned());
    bench.save("Mixed", &mixed);
    let segments = |id| {
        let stored = bench.store.track_file(id, TRACKED).unwrap().unwrap();
        file::segments(&file::read(&stored).unwrap())
    };
    for (from, into, names, count) in [
        ("Again", "Day 2", vec!["day2.gpx"], 1),
        ("Days", "Day 1", vec!["day1.gpx", "days.gpx"], 2),
        ("Route again", "Route", vec!["route.gpx"], 1),
        // `into` lacks day1.gpx, so the segment without a time of "Mixed" stays.
        ("Mixed", "Day 2 alone", vec!["day2.gpx", "day1.gpx"], 2),
    ] {
        let id = bench
            .adventures()
            .into_iter()
            .find(|adventure| adventure.name == into)
            .unwrap()
            .id;
        let (result, _output) = bench.run(from, into, "y\n");
        result.unwrap();
        let merged = bench.adventure(id);
        let joined = merged.track(TRACKED).unwrap();
        assert_eq!(joined.file_names, names, "{from}");
        assert_eq!(segments(id).len(), count, "{from}");
        assert_eq!(
            joined.stats,
            stats::of_segments(&segments(id), true).unwrap()
        );
    }
}

#[test]
fn a_track_that_another_glisr_added_after_the_read_stops_the_merge() {
    let bench = Bench::new();
    let ridge = bench.save("Ridge", &draft("planned.gpx", PLANNED, "ridge.gpx"));
    bench.save("Day 1", &draft("tracked_day1.gpx", TRACKED, "day1.gpx"));
    let adventures = bench.adventures();
    let (into, from) = (&adventures[0], &adventures[1]);
    bench.save("Ridge", &draft("tracked_day2.gpx", TRACKED, "day2.gpx"));
    let error = super::super::merge(&bench.store, from, into, KeepPlanned::Into, &TimeZone::UTC)
        .unwrap_err();
    assert!(
        error.to_string().contains("changed after the read"),
        "{error}"
    );
    let kept = bench.adventure(ridge);
    assert_eq!(kept.track(TRACKED).unwrap().file_names, ["day2.gpx"]);
    assert_eq!(bench.adventures().len(), 2);
}
