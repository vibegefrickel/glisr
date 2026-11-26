//! `glisr route import`, `export` and `list` on a temporary store and the test server, with the
//! invented fixtures.

use jiff::civil::date;

use super::*;
use crate::{
    http::{
        self,
        server::{Reply, Server},
    },
    model::Status,
    paths::Paths,
    tracks::{export::export, list::list},
};

const VILLAGE: &str = include_str!("../../geo/fixtures/reverse_weissenbach.json");

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("src/tracks/fixtures")
        .join(name)
}

/// A store below a tempdir and a test server for the elevations and the names.
struct Bench {
    server: Server,
    store: Store,
    dir: tempfile::TempDir,
}

impl Bench {
    async fn new(elevation: Reply, reverse: Reply) -> Self {
        let server = Server::start(vec![("/v1/elevation", elevation), ("/reverse", reverse)]).await;
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(Paths::below(dir.path()).database_file()).unwrap();
        Self { server, store, dir }
    }

    async fn plain() -> Self {
        Self::new(Reply::status(500), Reply::ok(VILLAGE)).await
    }

    /// Imports a fixture and answers the questions with `typed`. Returns the result and the
    /// output.
    async fn import(
        &self,
        name: &str,
        kind: TrackKind,
        to: Option<&str>,
        typed: &str,
    ) -> (Result<Option<AdventureId>>, String) {
        self.import_file(&fixture(name), kind, to, typed).await
    }

    /// Imports the file at `file`, as `import` does with a fixture.
    async fn import_file(
        &self,
        file: &Path,
        kind: TrackKind,
        to: Option<&str>,
        typed: &str,
    ) -> (Result<Option<AdventureId>>, String) {
        let client = http::http_client(Duration::from_secs(5)).unwrap();
        let services = Services {
            client: &client,
            elevation: self.server.base(),
            reverse: self.server.base(),
            pause: Duration::ZERO,
        };
        let request = Request {
            file,
            kind,
            to,
            name: None,
            zone: &TimeZone::UTC,
        };
        let mut output = Vec::new();
        let result = import(
            &services,
            &self.store,
            &request,
            &mut typed.as_bytes(),
            &mut output,
        )
        .await;
        (result, String::from_utf8(output).unwrap())
    }

    fn adventures(&self) -> Vec<Adventure> {
        self.store.adventures().unwrap()
    }

    /// A start date for a planned adventure. H1 has no command for it yet.
    fn set_start_date(&self, id: AdventureId, day: &str) {
        rusqlite::Connection::open(Paths::below(self.dir.path()).database_file())
            .unwrap()
            .execute(
                "UPDATE adventures SET start_date = ?1 WHERE id = ?2",
                (day, id.0),
            )
            .unwrap();
    }
}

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
async fn the_missing_elevations_come_from_open_meteo_and_go_into_the_file() {
    let bench = Bench::new(
        Reply::ok(r#"{"elevation":[700.0,740.0,720.0]}"#),
        Reply::ok(VILLAGE),
    )
    .await;
    let (result, output) = bench
        .import("no_elevation.gpx", TrackKind::Planned, None, "")
        .await;
    let id = result.unwrap().unwrap();
    assert!(
        output.starts_with("Open-Meteo gave 3 missing elevations.\n"),
        "{output}"
    );
    let adventure = &bench.adventures()[0];
    let stats = adventure.track(TrackKind::Planned).unwrap().stats;
    assert_eq!((stats.lowest_m, stats.highest_m), (Some(700), Some(740)));
    assert_eq!((stats.ascent_m, stats.descent_m), (40, 20));
    let stored = bench
        .store
        .track_file(id, TrackKind::Planned)
        .unwrap()
        .unwrap();
    assert!(file::missing_elevations(&file::read(&stored).unwrap()).is_empty());
    let link = &adventure.links[0];
    assert_eq!(link.label, "Outdooractive planned");
    assert_eq!(link.url, "https://www.outdooractive.com/r/123456789");
}

#[tokio::test]
async fn without_an_answer_of_open_meteo_the_import_keeps_the_file() {
    let bench = Bench::plain().await;
    let (result, output) = bench
        .import("no_elevation.gpx", TrackKind::Planned, None, "")
        .await;
    let id = result.unwrap().unwrap();
    assert!(
        output.starts_with("3 points have no elevation, and Open-Meteo did not answer: "),
        "{output}"
    );
    let stats = bench.adventures()[0].tracks[0].stats;
    assert_eq!(stats.lowest_m, None);
    let stored = bench
        .store
        .track_file(id, TrackKind::Planned)
        .unwrap()
        .unwrap();
    let original = std::fs::read(fixture("no_elevation.gpx")).unwrap();
    assert_eq!(stored, original);
}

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
    let mut output = Vec::new();
    list(&bench.store, &mut output).unwrap();
    let text = String::from_utf8(output).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(
        lines[0],
        "  2  planned  no date  Example Ridge Trail · Weißenbach am Lech"
    );
    assert_eq!(lines[1], "     planned  3.6 km · ↑60 m ↓20 m · 300–350 m");
    assert_eq!(
        lines[2],
        "  1  done     2026-05-18  Day 1 · Weißenbach am Lech"
    );
    assert!(lines[3].contains(", moving 0:50 h"), "{text}");
}

/// Imports several fixtures in one call. Returns the result and the output.
async fn import_many(
    bench: &Bench,
    names: &[&str],
    name: Option<&str>,
    pause: Duration,
) -> (Result<()>, String) {
    let client = http::http_client(Duration::from_secs(5)).unwrap();
    let services = Services {
        client: &client,
        elevation: bench.server.base(),
        reverse: bench.server.base(),
        pause,
    };
    let files: Vec<PathBuf> = names.iter().map(|name| fixture(name)).collect();
    let request = Request {
        file: Path::new(""),
        kind: TrackKind::Planned,
        to: None,
        name,
        zone: &TimeZone::UTC,
    };
    let mut output = Vec::new();
    let result = import_files(
        &services,
        &bench.store,
        &files,
        &request,
        &mut &b""[..],
        &mut output,
    )
    .await;
    (result, String::from_utf8(output).unwrap())
}

#[tokio::test]
async fn several_files_import_one_after_the_other_with_a_pause() {
    let bench = Bench::plain().await;
    let start = std::time::Instant::now();
    let (result, output) = import_many(
        &bench,
        &["planned.gpx", "missing.gpx", "tracked_day1.gpx"],
        None,
        Duration::from_millis(30),
    )
    .await;
    assert!(start.elapsed() >= Duration::from_millis(60));
    assert_eq!(
        result.unwrap_err().to_string(),
        "1 of 3 files did not import"
    );
    assert!(output.contains("missing.gpx: cannot read"), "{output}");
    let names: Vec<String> = bench
        .adventures()
        .into_iter()
        .map(|adventure| adventure.name)
        .collect();
    assert_eq!(names, ["Example Ridge Trail", "Day 1"]);
}

#[tokio::test]
async fn one_file_gives_its_own_error_and_a_name_needs_one_file() {
    let bench = Bench::plain().await;
    let (result, _) = import_many(&bench, &["missing.gpx"], None, Duration::ZERO).await;
    assert!(format!("{:#}", result.unwrap_err()).starts_with("cannot read"));
    let (result, _) = import_many(&bench, &["planned.gpx"], Some("Crest"), Duration::ZERO).await;
    result.unwrap();
    assert_eq!(bench.adventures()[0].name, "Crest");
    let (result, _) = import_many(
        &bench,
        &["planned.gpx", "tracked_day1.gpx"],
        Some("Crest"),
        Duration::ZERO,
    )
    .await;
    assert_eq!(
        result.unwrap_err().to_string(),
        "--name works with one file only"
    );
    assert_eq!(bench.adventures().len(), 1);
}
