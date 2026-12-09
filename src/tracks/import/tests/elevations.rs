//! The missing elevations of a file from Open-Meteo, and the import without an answer.

use super::*;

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
        output.starts_with("Filled 3 missing elevations.\n"),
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

/// An output that takes no text, as a closed stdout.
struct Closed;

impl Write for Closed {
    fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
        Err(std::io::ErrorKind::BrokenPipe.into())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[tokio::test]
async fn a_closed_output_stops_the_load_after_the_fill() {
    let filled = Bench::new(
        Reply::ok(r#"{"elevation":[700.0,740.0,720.0]}"#),
        Reply::ok(VILLAGE),
    )
    .await;
    let failed = Bench::plain().await;
    let client = http::http_client(Duration::from_secs(5)).unwrap();
    for bench in [filled, failed] {
        let services = Services {
            client: &client,
            elevation: bench.server.base(),
            reverse: bench.server.base(),
            pause: Duration::ZERO,
            asked_web: AtomicBool::new(false),
            offline: None,
        };
        let error = load(&services, &fixture("no_elevation.gpx"), &mut Closed)
            .await
            .unwrap_err();
        assert_eq!(
            error
                .downcast_ref::<std::io::Error>()
                .map(std::io::Error::kind),
            Some(std::io::ErrorKind::BrokenPipe)
        );
    }
}
