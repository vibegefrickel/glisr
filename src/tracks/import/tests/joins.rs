//! A second file for a track of the same kind: the known segments and days, the new ones, and
//! the answer no.

use super::*;
use crate::tracks::{Point, import::draft::segment_days};

#[tokio::test]
async fn a_second_tracked_file_adds_its_segments_after_y() {
    let bench = Bench::plain().await;
    let (first, _) = bench
        .import("tracked_day1.gpx", TrackKind::Tracked, None, "")
        .await;
    let id = first.unwrap().unwrap();
    let (result, output) = bench
        .import("tracked_day2.gpx", TrackKind::Tracked, Some("1"), "y\n")
        .await;
    assert_eq!(result.unwrap(), Some(id));
    assert!(
        output.contains("Add 2026-05-19 from tracked_day2.gpx?"),
        "{output}"
    );
    assert!(output.ends_with("  Added 2026-05-19.\n"), "{output}");
    let adventure = &bench.adventures()[0];
    assert_eq!(adventure.end_date, Some(date(2026, 5, 19)));
    let track = adventure.track(TrackKind::Tracked).unwrap();
    assert_eq!(track.file_names, ["tracked_day1.gpx", "tracked_day2.gpx"]);
    assert_eq!(track.stats.total_s, Some((80 + 40) * 60));
    let stored = bench
        .store
        .track_file(id, TrackKind::Tracked)
        .unwrap()
        .unwrap();
    assert_eq!(file::segments(&file::read(&stored).unwrap()).len(), 2);
}

#[tokio::test]
async fn the_same_tracked_file_two_times_adds_nothing() {
    let bench = Bench::plain().await;
    let (first, _) = bench
        .import("tracked_day1.gpx", TrackKind::Tracked, None, "")
        .await;
    first.unwrap().unwrap();
    let before = bench.adventures();
    let (result, output) = bench
        .import("tracked_day1.gpx", TrackKind::Tracked, Some("1"), "y\n")
        .await;
    assert_eq!(result.unwrap(), None);
    assert!(
        output.contains("has the segments of tracked_day1.gpx already. Nothing imported."),
        "{output}"
    );
    assert!(!output.contains("[y/N]"), "{output}");
    assert_eq!(bench.adventures(), before);
}

#[tokio::test]
async fn a_file_with_the_first_time_stamp_of_a_stored_segment_adds_nothing() {
    let bench = Bench::plain().await;
    let (first, _) = bench
        .import("tracked_day1.gpx", TrackKind::Tracked, None, "")
        .await;
    first.unwrap().unwrap();
    let (result, output) = bench
        .import("tracked_copy.gpx", TrackKind::Tracked, Some("1"), "y\n")
        .await;
    assert_eq!(result.unwrap(), None);
    assert!(output.contains("tracked_copy.gpx already."), "{output}");
    let track = bench.adventures()[0]
        .track(TrackKind::Tracked)
        .unwrap()
        .clone();
    assert_eq!(track.file_names, ["tracked_day1.gpx"]);
}

#[tokio::test]
async fn a_longer_recording_of_a_stored_segment_replaces_it() {
    let bench = Bench::plain().await;
    let (first, _) = bench
        .import("tracked_day1.gpx", TrackKind::Tracked, None, "")
        .await;
    let id = first.unwrap().unwrap();
    let (result, output) = bench
        .import(
            "tracked_day1_full.gpx",
            TrackKind::Tracked,
            Some("1"),
            "y\n",
        )
        .await;
    assert_eq!(result.unwrap(), Some(id));
    assert!(
        output.contains("Add 2026-05-18 from tracked_day1_full.gpx?"),
        "{output}"
    );
    let segments = stored_segments(&bench, id);
    assert_eq!(segments.len(), 1);
    assert_eq!(segments[0].len(), 7);
    // The shorter file again adds nothing.
    let (result, output) = bench
        .import("tracked_day1.gpx", TrackKind::Tracked, Some("1"), "y\n")
        .await;
    assert_eq!(result.unwrap(), None);
    assert!(output.contains("tracked_day1.gpx already."), "{output}");
}

/// The segments of the stored tracked track of `id`.
fn stored_segments(bench: &Bench, id: AdventureId) -> Vec<Vec<Point>> {
    let stored = bench
        .store
        .track_file(id, TrackKind::Tracked)
        .unwrap()
        .unwrap();
    file::segments(&file::read(&stored).unwrap())
}

#[tokio::test]
async fn a_file_with_a_known_day_and_a_new_day_adds_only_the_new_day() {
    let bench = Bench::plain().await;
    let (first, _) = bench
        .import("tracked_day1.gpx", TrackKind::Tracked, None, "")
        .await;
    let id = first.unwrap().unwrap();
    let (result, output) = bench
        .import("tracked_days.gpx", TrackKind::Tracked, Some("1"), "y\n")
        .await;
    assert_eq!(result.unwrap(), Some(id));
    assert!(
        output.contains("\"Day 1\" has 2026-05-18 already. Add 2026-05-19 from tracked_days.gpx?"),
        "{output}"
    );
    assert!(
        output.ends_with("  Skipped 2026-05-18 (already in the track). Added 2026-05-19.\n"),
        "{output}"
    );
    let adventure = &bench.adventures()[0];
    assert_eq!(adventure.end_date, Some(date(2026, 5, 19)));
    let track = adventure.track(TrackKind::Tracked).unwrap();
    assert_eq!(track.file_names, ["tracked_day1.gpx", "tracked_days.gpx"]);
    assert_eq!(track.stats.total_s, Some((80 + 40) * 60));
    assert_eq!(stored_segments(&bench, id).len(), 2);
}

#[tokio::test]
async fn a_file_with_only_known_days_adds_nothing() {
    let bench = Bench::plain().await;
    bench
        .import("tracked_day1.gpx", TrackKind::Tracked, None, "")
        .await
        .0
        .unwrap();
    bench
        .import("tracked_day2.gpx", TrackKind::Tracked, Some("1"), "y\n")
        .await
        .0
        .unwrap();
    let before = bench.adventures();
    let (result, output) = bench
        .import("tracked_days.gpx", TrackKind::Tracked, Some("1"), "y\n")
        .await;
    assert_eq!(result.unwrap(), None);
    assert!(
        output.contains("has the segments of tracked_days.gpx already. Nothing imported."),
        "{output}"
    );
    assert!(!output.contains("[y/N]"), "{output}");
    assert_eq!(bench.adventures(), before);
}

#[tokio::test]
async fn a_known_file_name_with_a_new_day_adds_the_day() {
    let bench = Bench::plain().await;
    let (first, _) = bench
        .import("tracked_day1.gpx", TrackKind::Tracked, None, "")
        .await;
    let id = first.unwrap().unwrap();
    // The recorder used the same file name for the second day.
    let dir = tempfile::tempdir().unwrap();
    let renamed = dir.path().join("tracked_day1.gpx");
    std::fs::copy(fixture("tracked_day2.gpx"), &renamed).unwrap();
    let (result, output) = bench
        .import_file(&renamed, TrackKind::Tracked, Some("1"), "y\n")
        .await;
    assert_eq!(result.unwrap(), Some(id));
    assert!(output.ends_with("  Added 2026-05-19.\n"), "{output}");
    let track = bench.adventures()[0]
        .track(TrackKind::Tracked)
        .unwrap()
        .clone();
    assert_eq!(track.file_names, ["tracked_day1.gpx"]);
    assert_eq!(stored_segments(&bench, id).len(), 2);
}

#[tokio::test]
async fn a_file_without_times_joins_once_by_its_file_name() {
    let bench = Bench::plain().await;
    let (first, _) = bench
        .import("tracked_day1.gpx", TrackKind::Tracked, None, "")
        .await;
    let id = first.unwrap().unwrap();
    let (result, output) = bench
        .import("planned.gpx", TrackKind::Tracked, Some("1"), "y\n")
        .await;
    assert_eq!(result.unwrap(), Some(id));
    assert!(
        output.contains("\"Day 1\" has a tracked track. Add the segments of planned.gpx?"),
        "{output}"
    );
    assert!(!output.contains("Added"), "{output}");
    assert_eq!(stored_segments(&bench, id).len(), 2);
    let before = bench.adventures();
    let (result, output) = bench
        .import("planned.gpx", TrackKind::Tracked, Some("1"), "y\n")
        .await;
    assert_eq!(result.unwrap(), None);
    assert!(
        output.contains("has the segments of planned.gpx already. Nothing imported."),
        "{output}"
    );
    assert_eq!(bench.adventures(), before);
}

#[tokio::test]
async fn no_to_a_question_imports_nothing() {
    let bench = Bench::plain().await;
    bench
        .import("tracked_day1.gpx", TrackKind::Tracked, None, "")
        .await
        .0
        .unwrap();
    let (result, output) = bench
        .import("tracked_day2.gpx", TrackKind::Tracked, Some("Day 1"), "\n")
        .await;
    assert_eq!(result.unwrap(), None);
    assert!(output.ends_with("Nothing imported.\n"), "{output}");
    bench
        .import("planned.gpx", TrackKind::Planned, Some("1"), "")
        .await
        .0
        .unwrap();
    let (result, output) = bench
        .import("planned.gpx", TrackKind::Planned, Some("1"), "no\n")
        .await;
    assert_eq!(result.unwrap(), None);
    assert!(
        output.contains("has a planned track. Replace it?"),
        "{output}"
    );
    let track = bench.adventures()[0]
        .track(TrackKind::Tracked)
        .unwrap()
        .clone();
    assert_eq!(track.file_names, ["tracked_day1.gpx"]);
}

/// The answers of the user, and a change of the store by another glisr before the first answer.
struct Meddling<'a, F: FnMut()> {
    meddle: Option<F>,
    typed: &'a [u8],
}

impl<F: FnMut()> std::io::Read for Meddling<'_, F> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.fill_buf()?;
        self.typed.read(buf)
    }
}

impl<F: FnMut()> BufRead for Meddling<'_, F> {
    fn fill_buf(&mut self) -> std::io::Result<&[u8]> {
        if let Some(mut meddle) = self.meddle.take() {
            meddle();
        }
        Ok(self.typed)
    }

    fn consume(&mut self, amount: usize) {
        self.typed.consume(amount);
    }
}

#[tokio::test]
async fn a_track_that_changed_during_the_question_stops_the_import() {
    let bench = Bench::plain().await;
    let (first, _) = bench
        .import("tracked_day1.gpx", TrackKind::Tracked, None, "")
        .await;
    let id = first.unwrap().unwrap();
    let database = Paths::below(bench.dir.path()).database_file();
    // The Routes tab appends another day while the command waits for `y`.
    let mut input = Meddling {
        meddle: Some(|| {
            rusqlite::Connection::open(&database)
                .unwrap()
                .execute(
                    "UPDATE tracks SET file_names = file_names || char(10) || 'day3.gpx',
                         gpx = CAST(gpx || x'0a' AS BLOB)",
                    [],
                )
                .unwrap();
        }),
        typed: b"y\n",
    };
    let mut output = Vec::new();
    let error = bench
        .import_to(
            &fixture("tracked_day2.gpx"),
            TrackKind::Tracked,
            Some("1"),
            &mut input,
            &mut output,
        )
        .await
        .unwrap_err();
    assert!(
        error.to_string().contains("changed during the import"),
        "{error}"
    );
    let track = bench.adventures()[0].track(TrackKind::Tracked).cloned();
    assert_eq!(track.unwrap().file_names, ["tracked_day1.gpx", "day3.gpx"]);
    let stored = bench.store.track_file(id, TrackKind::Tracked).unwrap();
    assert_eq!(
        file::segments(&file::read(&stored.unwrap()).unwrap()).len(),
        1
    );
}

#[test]
fn a_stray_time_years_before_the_trip_gives_no_day() {
    let point = |time: &str| Point {
        coordinate: crate::model::Coordinate {
            latitude: 50.9,
            longitude: 10.3,
        },
        elevation: None,
        time: Some(time.parse().unwrap()),
    };
    let segment = [
        point("2019-04-07T07:00:00Z"),
        point("2026-05-18T07:00:00Z"),
        point("2026-05-19T15:00:00Z"),
    ];
    let day = |text: &str| text.parse::<jiff::civil::Date>().unwrap();
    assert_eq!(
        segment_days(&segment, &TimeZone::UTC),
        Some((day("2026-05-18"), day("2026-05-19")))
    );
}
