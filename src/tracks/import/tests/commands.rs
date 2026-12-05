//! `glisr route export` and `glisr route list` after an import.

use super::*;
use crate::tracks::{export::export, list::list};

#[tokio::test]
async fn an_exported_track_has_the_points_of_the_imported_file() {
    let bench = Bench::plain().await;
    bench
        .import("tracked_day1.gpx", TrackKind::Tracked, None, "")
        .await
        .0
        .unwrap();
    let out = bench.dir.path().join("out.gpx");
    let mut output = Vec::new();
    export(
        &bench.store,
        "Day 1",
        TrackKind::Tracked,
        Some(&out),
        &mut output,
    )
    .unwrap();
    assert_eq!(
        String::from_utf8(output).unwrap(),
        format!(
            "Wrote the tracked track of \"Day 1\" to {}\n",
            out.display()
        )
    );
    let original = std::fs::read(fixture("tracked_day1.gpx")).unwrap();
    let exported = std::fs::read(&out).unwrap();
    assert_eq!(
        file::segments(&file::read(&exported).unwrap()),
        file::segments(&file::read(&original).unwrap())
    );
    let mut stdout = Vec::new();
    export(&bench.store, "1", TrackKind::Tracked, None, &mut stdout).unwrap();
    assert_eq!(stdout, original);
    let error = export(&bench.store, "1", TrackKind::Planned, None, &mut Vec::new()).unwrap_err();
    assert_eq!(error.to_string(), "\"Day 1\" has no planned track");
    // A file in the place of the folder blocks the write.
    std::fs::write(bench.dir.path().join("file"), "").unwrap();
    let blocked = bench.dir.path().join("file").join("out.gpx");
    let error = export(
        &bench.store,
        "1",
        TrackKind::Tracked,
        Some(&blocked),
        &mut Vec::new(),
    )
    .unwrap_err();
    assert!(error.to_string().starts_with("cannot write "), "{error}");
}

#[tokio::test]
async fn the_list_shows_the_planned_adventures_first_then_the_done_ones() {
    let bench = Bench::plain().await;
    let mut output = Vec::new();
    list(&bench.store, &mut output).unwrap();
    assert!(
        String::from_utf8(output)
            .unwrap()
            .starts_with("No adventures yet.")
    );
    bench
        .import("tracked_day1.gpx", TrackKind::Tracked, None, "")
        .await
        .0
        .unwrap();
    bench
        .import("planned.gpx", TrackKind::Planned, None, "")
        .await
        .0
        .unwrap();
    bench
        .store
        .set_activity(AdventureId(1), crate::model::Activity::Bike)
        .unwrap();
    let mut output = Vec::new();
    list(&bench.store, &mut output).unwrap();
    let text = String::from_utf8(output).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(
        lines[0],
        "  2  planned  hike      no date  Example Ridge Trail · Weißenbach am Lech"
    );
    assert_eq!(lines[1], "     planned  3.6 km · ↑60 m ↓20 m · 300–350 m");
    assert_eq!(
        lines[2],
        "  1  done     bike      2026-05-18  Day 1 · Weißenbach am Lech"
    );
    assert!(lines[3].contains(", moving 0:50 h"), "{text}");
}

#[tokio::test]
async fn the_list_names_each_part_of_a_trip_in_parts() {
    let bench = Bench::plain().await;
    let id = bench.store.add_adventure("Ridge").unwrap();
    let day = |day| date(2026, 5, day);
    bench
        .store
        .set_ranges(id, &[(day(2), day(3)), (day(16), day(16))])
        .unwrap();
    let mut output = Vec::new();
    list(&bench.store, &mut output).unwrap();
    assert_eq!(
        String::from_utf8(output).unwrap().lines().next(),
        Some("  1  planned  hike      2026-05-02 – 2026-05-03, 2026-05-16  Ridge")
    );
}

#[tokio::test]
async fn a_closed_output_fails_after_the_save_of_an_import_and_after_the_write_of_an_export() {
    use crate::test_support::FailingWriter;
    let bench = Bench::plain().await;
    let result = bench
        .import_to(
            &fixture("tracked_day1.gpx"),
            TrackKind::Tracked,
            None,
            &mut &b""[..],
            &mut FailingWriter("Imported the"),
        )
        .await;
    result.unwrap_err();
    // The store holds the track, because the report comes after the save.
    let names: Vec<_> = bench.adventures().into_iter().map(|a| a.name).collect();
    assert_eq!(names, ["Day 1"]);
    let out = bench.dir.path().join("out.gpx");
    let error = export(
        &bench.store,
        "Day 1",
        TrackKind::Tracked,
        Some(&out),
        &mut FailingWriter(""),
    )
    .unwrap_err();
    assert!(
        error.to_string().contains("the output is closed"),
        "{error}"
    );
    assert!(out.exists());
}
