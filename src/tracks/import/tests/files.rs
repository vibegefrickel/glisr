//! The import of several files with the pause between two files, and the errors of one file.

use super::*;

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
        offline: None,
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
