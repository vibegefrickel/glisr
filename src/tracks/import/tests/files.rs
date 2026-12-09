//! The import of several files with the pause between two files, and the errors of one file.

use super::*;

/// Imports several fixtures in one call. Returns the result and the output.
async fn import_many(
    bench: &Bench,
    names: &[&str],
    name: Option<&str>,
    pause: Duration,
) -> (Result<()>, String) {
    import_with(bench, names, name, pause, None).await
}

/// `import_many` with the offline file `offline`.
async fn import_with(
    bench: &Bench,
    names: &[&str],
    name: Option<&str>,
    pause: Duration,
    offline: Option<&crate::offline::Source>,
) -> (Result<()>, String) {
    let client = http::http_client(Duration::from_secs(5)).unwrap();
    let services = Services {
        client: &client,
        elevation: bench.server.base(),
        reverse: bench.server.base(),
        pause,
        asked_web: AtomicBool::new(false),
        offline,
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
    // Only the planned file asked Nominatim, so only the second file waits.
    assert!(start.elapsed() >= Duration::from_millis(30));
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
async fn a_file_that_asked_no_web_service_gives_no_pause() {
    let bench = Bench::plain().await;
    // The pause of an hour would stop the test. The files that do not read ask nothing.
    let import = import_many(
        &bench,
        &["missing.gpx", "missing.gpx", "planned.gpx"],
        None,
        Duration::from_secs(3600),
    );
    let (result, output) = tokio::time::timeout(Duration::from_secs(10), import)
        .await
        .unwrap();
    assert_eq!(
        result.unwrap_err().to_string(),
        "2 of 3 files did not import"
    );
    assert!(output.contains("Imported the planned track"), "{output}");
}

#[tokio::test]
async fn a_region_from_the_offline_file_asks_no_web_service_and_gives_no_pause() {
    use crate::{
        model::Coordinate,
        offline::{self, feature::Place},
        paths::Paths,
    };
    let bench = Bench::plain().await;
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::below(dir.path());
    let fixtown = Place {
        name: "Fixtown".to_owned(),
        kind: "town".to_owned(),
        at: Coordinate {
            latitude: 50.91,
            longitude: 10.31,
        },
        population: 5000,
    };
    let poly = "t\n1\n 10.0 50.0\n 11.0 50.0\n 11.0 51.0\n 10.0 51.0\n 10.0 50.0\nEND\nEND\n";
    offline::write_test_file(&paths, vec![fixtown], poly);
    let source = offline::Source::new(&paths);
    // The pause of an hour would stop the test: the two planned files ask no web service.
    let import = import_with(
        &bench,
        &["planned.gpx", "planned.gpx"],
        None,
        Duration::from_secs(3600),
        Some(&source),
    );
    let (result, _) = tokio::time::timeout(Duration::from_secs(10), import)
        .await
        .unwrap();
    result.unwrap();
    let regions: Vec<Option<String>> = bench
        .adventures()
        .into_iter()
        .map(|adventure| adventure.region)
        .collect();
    assert_eq!(
        regions,
        [Some("Fixtown".to_owned()), Some("Fixtown".to_owned())]
    );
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

#[tokio::test]
async fn several_good_files_import_without_an_error() {
    let bench = Bench::plain().await;
    let (result, output) = import_many(
        &bench,
        &["planned.gpx", "tracked_day1.gpx"],
        None,
        Duration::ZERO,
    )
    .await;
    result.unwrap();
    assert_eq!(output.matches("Imported the planned track").count(), 2);
    assert_eq!(bench.adventures().len(), 2);
}
