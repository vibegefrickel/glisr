//! The adventure that a file goes into, its name and its region, and the errors of an unknown
//! adventure and a missing file.

use super::*;

#[tokio::test]
async fn a_planned_file_makes_a_new_adventure_with_the_name_of_its_start() {
    let bench = Bench::plain().await;
    let (result, output) = bench
        .import("planned.gpx", TrackKind::Planned, None, "")
        .await;
    let id = result.unwrap().unwrap();
    let adventure = &bench.adventures()[0];
    assert_eq!(adventure.id, id);
    assert_eq!(adventure.name, "Example Ridge Trail");
    assert_eq!(adventure.status, Status::Planned);
    assert_eq!(adventure.region.as_deref(), Some("Weißenbach am Lech"));
    assert!(
        output.starts_with(
            "Imported the planned track into the new adventure 1 \"Example Ridge Trail\", \
             start near Weißenbach am Lech.\n  "
        ),
        "{output}"
    );
    let requests = bench.server.requests();
    assert!(
        requests
            .iter()
            .all(|request| !request.contains("/v1/elevation"))
    );
    assert!(
        requests[0].contains("/reverse?lat=50.9&lon=10.3"),
        "{requests:?}"
    );
}

#[tokio::test]
async fn a_failed_name_lookup_leaves_the_adventure_without_a_region() {
    let bench = Bench::new(Reply::status(500), Reply::status(503)).await;
    let (result, output) = bench
        .import("planned.gpx", TrackKind::Planned, None, "")
        .await;
    result.unwrap().unwrap();
    assert_eq!(bench.adventures()[0].region, None);
    assert!(!output.contains("start near"), "{output}");
}

#[tokio::test]
async fn a_planned_file_names_the_region_again_and_a_tracked_file_keeps_it() {
    let bench = Bench::plain().await;
    let (result, _) = bench
        .import("planned.gpx", TrackKind::Planned, None, "")
        .await;
    result.unwrap().unwrap();
    rusqlite::Connection::open(Paths::below(bench.dir.path()).database_file())
        .unwrap()
        .execute("UPDATE adventures SET region = 'Old Region'", [])
        .unwrap();
    let lookups = || {
        bench
            .server
            .requests()
            .iter()
            .filter(|request| request.contains("/reverse"))
            .count()
    };
    assert_eq!(lookups(), 1);
    let (result, _) = bench
        .import("tracked_day1.gpx", TrackKind::Tracked, Some("1"), "")
        .await;
    result.unwrap().unwrap();
    assert_eq!(lookups(), 1);
    assert_eq!(bench.adventures()[0].region.as_deref(), Some("Old Region"));
    let (result, _) = bench
        .import("planned.gpx", TrackKind::Planned, Some("1"), "y\n")
        .await;
    result.unwrap().unwrap();
    assert_eq!(lookups(), 2);
    assert_eq!(
        bench.adventures()[0].region.as_deref(),
        Some("Weißenbach am Lech")
    );
}

#[tokio::test]
async fn a_tracked_file_joins_its_planned_adventure_after_y() {
    let bench = Bench::plain().await;
    let (planned, _) = bench
        .import("planned.gpx", TrackKind::Planned, None, "")
        .await;
    bench.set_start_date(planned.unwrap().unwrap(), "2026-05-17");
    let (result, output) = bench
        .import("tracked_day1.gpx", TrackKind::Tracked, None, "y\n")
        .await;
    assert!(
        output.starts_with(
            "Add the track to the planned adventure \"Example Ridge Trail\" of 2026-05-17? [y/N] "
        ),
        "{output}"
    );
    assert_eq!(result.unwrap(), Some(AdventureId(1)));
    let adventures = bench.adventures();
    assert_eq!(adventures.len(), 1);
    let adventure = &adventures[0];
    assert_eq!(adventure.status, Status::Done);
    assert_eq!(adventure.start_date, Some(date(2026, 5, 17)));
    assert_eq!(adventure.end_date, Some(date(2026, 5, 18)));
    let stats = adventure.track(TrackKind::Tracked).unwrap().stats;
    assert_eq!(stats.total_s, Some(80 * 60));
    assert_eq!(stats.moving_s, Some(50 * 60));
}

#[tokio::test]
async fn a_tracked_file_without_y_makes_a_done_adventure() {
    let bench = Bench::plain().await;
    let (planned, _) = bench
        .import("planned.gpx", TrackKind::Planned, None, "")
        .await;
    bench.set_start_date(planned.unwrap().unwrap(), "2026-05-18");
    let (result, _) = bench
        .import("tracked_day1.gpx", TrackKind::Tracked, None, "n\n")
        .await;
    assert_eq!(result.unwrap(), Some(AdventureId(2)));
    let adventures = bench.adventures();
    assert_eq!(adventures[0].status, Status::Planned);
    assert_eq!(adventures[1].name, "Day 1");
    assert_eq!(adventures[1].status, Status::Done);
    assert_eq!(adventures[1].start_date, Some(date(2026, 5, 18)));
}

#[tokio::test]
async fn the_first_day_of_a_plan_of_three_days_gets_the_question() {
    let bench = Bench::plain().await;
    let (planned, _) = bench
        .import("planned_days.gpx", TrackKind::Planned, None, "")
        .await;
    bench.set_start_date(planned.unwrap().unwrap(), "2026-05-18");
    // Day 1 lies on the plan, and covers only a part of it.
    let (result, output) = bench
        .import("tracked_day1.gpx", TrackKind::Tracked, None, "y\n")
        .await;
    assert!(
        output.starts_with(
            "Add the track to the planned adventure \"Example Three Days\" of 2026-05-18? [y/N] "
        ),
        "{output}"
    );
    assert_eq!(result.unwrap(), Some(AdventureId(1)));
    assert_eq!(bench.adventures().len(), 1);
}

#[tokio::test]
async fn a_tracked_file_on_another_way_gets_no_question() {
    let bench = Bench::plain().await;
    let (planned, _) = bench
        .import("planned.gpx", TrackKind::Planned, None, "")
        .await;
    bench.set_start_date(planned.unwrap().unwrap(), "2026-05-18");
    // The detour has the start, the end and the day of the plan, but another way.
    let (result, output) = bench
        .import("tracked_detour.gpx", TrackKind::Tracked, None, "y\n")
        .await;
    assert!(!output.contains("planned adventure"), "{output}");
    assert_eq!(result.unwrap(), Some(AdventureId(2)));
    let adventures = bench.adventures();
    assert_eq!(adventures[1].name, "Detour Tour");
    assert!(adventures[0].track(TrackKind::Tracked).is_none());
}

#[tokio::test]
async fn an_unknown_adventure_and_a_missing_file_are_errors() {
    let bench = Bench::plain().await;
    let (result, _) = bench
        .import("planned.gpx", TrackKind::Planned, Some("Lake"), "")
        .await;
    assert!(result.unwrap_err().to_string().contains("no adventure"));
    let (result, _) = bench
        .import("missing.gpx", TrackKind::Planned, None, "")
        .await;
    assert!(format!("{:#}", result.unwrap_err()).contains("cannot read"));
    assert!(bench.adventures().is_empty());
}

#[tokio::test]
async fn a_file_without_a_name_makes_an_adventure_with_the_file_stem() {
    let bench = Bench::plain().await;
    let named = std::fs::read_to_string(fixture("planned.gpx")).unwrap();
    let unnamed = named.replace("<name>Example Ridge Trail</name>", "");
    let file = bench.dir.path().join("lake-loop.gpx");
    std::fs::write(&file, unnamed).unwrap();
    let (result, _) = bench.import_file(&file, TrackKind::Planned, None, "").await;
    result.unwrap().unwrap();
    assert_eq!(bench.adventures()[0].name, "lake-loop");
}

#[test]
fn a_path_without_a_file_name_keeps_the_whole_path() {
    assert_eq!(file_name(Path::new("/")), "/");
    assert_eq!(file_name(Path::new("tracks/ridge.gpx")), "ridge.gpx");
}
