//! The commands that ask a service, against the test server: `weather add` and `route import`,
//! and `route merge` with its question.

use super::*;

const SEVERAL: &str = include_str!("../../geo/fixtures/search_leipzig.json");
const VILLAGE: &str = include_str!("../../geo/fixtures/reverse_weissenbach.json");

/// A bench with the routes of the track import: no elevations and the name of a village.
fn route_bench() -> Bench {
    Bench::new(vec![
        ("/v1/elevation", Reply::status(500)),
        ("/reverse", Reply::ok(VILLAGE)),
    ])
}

#[test]
fn weather_add_asks_the_search_and_reads_the_number_from_the_input() {
    let bench = Bench::new(vec![("/v1/search", Reply::ok(SEVERAL))]);
    let (result, output) = bench.run(&["weather", "add", "Leip", "zig"], "3\n");
    result.unwrap();
    assert_eq!(
        bench.server.requests(),
        ["/v1/search?name=Leip+zig&count=8&language=en"]
    );
    assert!(
        output.contains(" 3  Leipzig Bluff, Tasmania, Australia"),
        "{output}"
    );
    assert!(output.ends_with(
        "Number of the place (1-8): Added Leipzig Bluff, Tasmania (-41.8400, 147.9800) to the \
         places\n"
    ));
    let places = bench.store().places().unwrap();
    assert_eq!(places.len(), 1);
    assert_eq!(places[0].name.as_deref(), Some("Leipzig Bluff, Tasmania"));
}

#[test]
fn route_import_asks_the_services_and_saves_each_file_with_its_kind() {
    let bench = route_bench();
    let ridge = fixture("tracks/fixtures/planned.gpx");
    let flat = fixture("tracks/fixtures/no_elevation.gpx");
    let (result, output) = bench.run(&["route", "import", &ridge, &flat, "--planned"], "");
    result.unwrap();
    assert!(
        output.starts_with(
            "Imported the planned track into the new adventure 1 \"Example Ridge Trail\", start \
             near Weißenbach am Lech.\n"
        ),
        "{output}"
    );
    assert!(output.contains("3 points have no elevation, and Open-Meteo did not answer"));
    let requests = bench.server.requests();
    assert_eq!(requests.len(), 3, "{requests:?}");
    assert!(requests[1].starts_with("/v1/elevation?latitude=47.5"));
    let adventures = bench.store().adventures().unwrap();
    let names: Vec<_> = adventures
        .iter()
        .map(|adventure| adventure.name.as_str())
        .collect();
    assert_eq!(names, ["Example Ridge Trail", "Example Valley Loop"]);
    let day = fixture("tracks/fixtures/tracked_day1.gpx");
    let (result, output) = bench.run(&["route", "import", &day, "--tracked", "--to", "1"], "");
    result.unwrap();
    assert!(output.starts_with("Imported the tracked track into the adventure 1.\n"));
    let kinds: Vec<_> = bench.store().adventures().unwrap()[0]
        .tracks
        .iter()
        .map(|track| track.kind)
        .collect();
    assert_eq!(kinds, [TrackKind::Planned, TrackKind::Tracked]);
}

#[test]
fn route_regions_asks_the_start_of_each_track_and_keeps_current_regions() {
    let bench = route_bench();
    let ridge = fixture("tracks/fixtures/planned.gpx");
    let flat = fixture("tracks/fixtures/no_elevation.gpx");
    let (result, _) = bench.run(&["route", "import", &ridge, &flat, "--planned"], "");
    result.unwrap();
    let before = bench.server.requests().len();
    let (result, output) = bench.run(&["route", "regions"], "");
    result.unwrap();
    assert_eq!(output, "All regions are current.\n");
    let asked = &bench.server.requests()[before..];
    assert_eq!(asked.len(), 2, "{asked:?}");
    assert!(asked.iter().all(|request| request.starts_with("/reverse")));
}

#[test]
fn route_sheet_writes_the_pdf_and_names_its_file() {
    if sheet::pdf::tests::menlo().is_none() {
        return;
    }
    let bench = route_bench();
    let ridge = fixture("tracks/fixtures/planned.gpx");
    let (result, _) = bench.run(&["route", "import", &ridge, "--planned"], "");
    result.unwrap();
    // The trim after the sheet always erases the tiles of a retired layer.
    let retired = bench.paths.tiles_dir().join("opentopomap/12/2170");
    std::fs::create_dir_all(&retired).unwrap();
    std::fs::write(retired.join("1386.png"), b"old").unwrap();
    let (result, output) = bench.run(&["route", "sheet", "Example Ridge Trail"], "");
    result.unwrap();
    assert!(!bench.paths.tiles_dir().join("opentopomap").exists());
    let path = Path::new(output.trim());
    assert_eq!(path.parent(), Some(bench.paths.sheets_dir().as_path()));
    assert_eq!(
        path.file_name().unwrap().to_string_lossy(),
        "1-example-ridge-trail.pdf"
    );
    assert!(std::fs::read(path).unwrap().starts_with(b"%PDF"));
}

#[test]
fn route_merge_reads_its_answer_from_the_input() {
    let bench = route_bench();
    let ridge = fixture("tracks/fixtures/planned.gpx");
    let day = fixture("tracks/fixtures/tracked_day1.gpx");
    let (result, _) = bench.run(&["route", "import", &ridge, &day, "--planned"], "");
    result.unwrap();
    let before = bench.store().adventures().unwrap();
    let (result, output) = bench.run(&["route", "merge", "Day 1", "Example Ridge Trail"], "n\n");
    result.unwrap();
    assert_eq!(
        output,
        "Merge \"Day 1\" into \"Example Ridge Trail\"? \"Day 1\" goes away. [y/N] Nothing \
         merged.\n"
    );
    assert_eq!(bench.store().adventures().unwrap(), before);
}
