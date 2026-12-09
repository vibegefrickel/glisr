//! The sheet on disk: the file name, the frame of the map, and a whole write of the PDF with the
//! tiles of the test server and without them. The track and the adventure are invented.

use std::{io::Cursor, time::Duration};

use image::{ImageFormat, Rgb, RgbImage};

use super::*;
use crate::{
    http::{
        self,
        server::{Reply, Server},
    },
    map::{fetch::Blocked, layer::Sources, render::Look, tiles::MAX_ZOOM},
    model::{AdventureTarget, Coordinate, Stats, TrackDraft, TrackKind, TrackSource},
};

/// The planned track of the fixtures, about 3.3 km to the north-east.
const GPX: &[u8] = include_bytes!("../tracks/fixtures/planned.gpx");

/// One grey tile as a PNG file.
fn tile() -> Vec<u8> {
    let mut bytes = Vec::new();
    RgbImage::from_pixel(256, 256, Rgb([200, 200, 200]))
        .write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png)
        .unwrap();
    bytes
}

fn at(latitude: f64, longitude: f64) -> Coordinate {
    Coordinate {
        latitude,
        longitude,
    }
}

/// A store below `dir` with the adventure "Ridge & Valley" and its planned track.
fn store_with_ridge(dir: &Path) -> (Store, AdventureId) {
    let store = Store::open(dir.join("glisr.sqlite3")).unwrap();
    let target = AdventureTarget::New("Ridge & Valley".to_owned());
    let id = store.save_track(&target, &ridge_draft()).unwrap();
    (store, id)
}

/// The planned track of "Ridge & Valley".
fn ridge_draft() -> TrackDraft {
    TrackDraft {
        kind: TrackKind::Planned,
        source: TrackSource::Brouter,
        file_names: vec!["planned.gpx".to_owned()],
        gpx: GPX.to_vec(),
        stats: Stats {
            distance_m: 3300,
            ascent_m: 60,
            descent_m: 20,
            lowest_m: Some(300),
            highest_m: Some(350),
            total_s: None,
            moving_s: None,
            start: at(50.9, 10.3),
            end: at(50.92, 10.34),
            south_west: at(50.9, 10.3),
            north_east: at(50.92, 10.34),
        },
        days: Vec::new(),
        region: Some("Example Village".to_owned()),
        link: None,
    }
}

#[test]
fn the_file_name_holds_the_id_and_the_name_in_small_letters() {
    let dir = tempfile::tempdir().unwrap();
    let (store, id) = store_with_ridge(dir.path());
    let prepared = prepare(&store, id).unwrap();
    assert_eq!(stem(&prepared.adventure), format!("{}-ridge-valley", id.0));
    assert_eq!(prepared.shape.lines[0].len(), 5);
    assert_eq!(prepared.there, None);
}

#[test]
fn a_new_sheet_removes_only_the_older_sheets_of_its_kind_and_id() {
    let dir = tempfile::tempdir().unwrap();
    let others = [
        "12-ridge.pdf",
        "list-1-summer.pdf",
        "list-12-summer.pdf",
        "transport-1-ridge.pdf",
        "trips-ridge.pdf",
        "weather-51.3396_12.3713-leipzig.pdf",
        "1-notes.txt",
    ];
    for name in std::iter::once(&"1-old-name.pdf").chain(&others) {
        std::fs::write(dir.path().join(name), b"old").unwrap();
    }
    let path = write_sheet(dir.path(), "1-", "1-ridge-valley", b"new").unwrap();
    assert_eq!(path, dir.path().join("1-ridge-valley.pdf"));
    assert!(!dir.path().join("1-old-name.pdf").exists());
    for name in others {
        assert!(dir.path().join(name).exists(), "{name}");
    }
    write_sheet(dir.path(), "list-1-", "list-1-winter", b"new").unwrap();
    assert!(!dir.path().join("list-1-summer.pdf").exists());
    assert!(dir.path().join("list-12-summer.pdf").exists());
    assert!(dir.path().join("1-ridge-valley.pdf").exists());
    // The same name again keeps its file.
    write_sheet(dir.path(), "trips-", "trips-ridge", b"new").unwrap();
    assert_eq!(
        std::fs::read(dir.path().join("trips-ridge.pdf")).unwrap(),
        b"new"
    );
}

#[test]
fn a_failed_write_keeps_the_older_sheet() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("1-old-name.pdf"), b"old").unwrap();
    // A directory with the name of the new sheet makes the write fail.
    std::fs::create_dir(dir.path().join("1-ridge.pdf")).unwrap();
    write_sheet(dir.path(), "1-", "1-ridge", b"new").unwrap_err();
    assert_eq!(
        std::fs::read(dir.path().join("1-old-name.pdf")).unwrap(),
        b"old"
    );
}

#[test]
fn a_long_name_gives_a_short_slug_without_a_dash_at_the_end() {
    let long = format!("{} Trail", "Ridge ".repeat(60));
    let short = slug(&long);
    assert!(short.len() <= 60, "{short}");
    assert!(
        short.starts_with("ridge-ridge-") && !short.ends_with('-'),
        "{short}"
    );
    assert_eq!(slug("Ridge & Valley"), "ridge-valley");
}

#[test]
fn the_map_goes_one_zoom_level_above_the_fit_so_the_tiles_stay_sharp() {
    let points = [at(50.9, 10.3), at(50.92, 10.34)];
    let frame = map::frame(&points, 100.0, MAX_ZOOM).unwrap();
    assert!(frame.scale <= 1.0, "{frame:?}");
    assert!(frame.zoom <= MAX_ZOOM);
    assert_eq!((frame.width, frame.height), map::size(100.0));
    // Both ends of the track lie inside the picture.
    for point in &points {
        let (x, y) = frame.pixel(*point);
        assert!((0.0..f64::from(frame.width)).contains(&x), "{x}");
        assert!((0.0..f64::from(frame.height)).contains(&y), "{y}");
    }
    assert_eq!(map::frame(&[], 100.0, MAX_ZOOM), None);
}

#[test]
fn the_map_of_a_track_across_the_antimeridian_stays_narrow() {
    let points = [at(-16.0, 179.9), at(-16.05, -179.9)];
    let frame = map::frame(&points, 100.0, MAX_ZOOM).unwrap();
    assert!(frame.zoom >= 8, "{frame:?}");
    for point in &points {
        let (x, _) = frame.pixel(*point);
        assert!((0.0..f64::from(frame.width)).contains(&x), "{x}");
    }
}

/// The POIs and their km belong to the track on top, so the maps and the profile take the
/// tracked track when the adventure has both.
#[test]
fn the_sheet_takes_the_track_on_top() {
    let dir = tempfile::tempdir().unwrap();
    let (store, id) = store_with_ridge(dir.path());
    let planned = prepare(&store, id).unwrap().shape;
    let tracked = include_bytes!("../tracks/fixtures/tracked_day1.gpx");
    let draft = TrackDraft {
        kind: TrackKind::Tracked,
        file_names: vec!["tracked_day1.gpx".to_owned()],
        gpx: tracked.to_vec(),
        ..ridge_draft()
    };
    store
        .save_track(&AdventureTarget::Existing(id), &draft)
        .unwrap();
    let shape = prepare(&store, id).unwrap().shape;
    assert_ne!(shape.lines, planned.lines);
    let expected = Shape::of(&file::segments(&file::read(tracked).unwrap()));
    assert_eq!(shape.lines, expected.lines);
}

#[test]
fn a_sheet_without_a_track_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("glisr.sqlite3")).unwrap();
    let error = prepare(&store, AdventureId(9)).unwrap_err();
    assert!(error.to_string().contains("gone"), "{error}");
}

#[tokio::test]
async fn write_puts_the_pdf_with_its_map_into_the_directory() {
    if pdf::tests::menlo().is_none() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let (store, id) = store_with_ridge(dir.path());
    let prepared = prepare(&store, id).unwrap();
    let server = Server::start(vec![("/osm/", Reply::ok(tile()))]).await;
    let tiles = map::Tiles {
        client: http::http_client(Duration::from_secs(5)).unwrap(),
        sources: Sources::below(server.base()),
        dir: dir.path().join("tiles"),
        look: Look::default(),
        blocked: Blocked::default(),
        offline: None,
    };
    let sheets = dir.path().join("sheets");
    let utc = &TimeZone::UTC;
    let path = write(&prepared, &tiles, &sheets, utc).await.unwrap();
    assert_eq!(
        path,
        sheets.join(format!("{}.pdf", stem(&prepared.adventure)))
    );
    let pdf = std::fs::read(&path).unwrap();
    assert!(pdf.starts_with(b"%PDF"));
    // One map page for 3.3 km, no list page without POIs.
    assert_eq!(pdf::tests::page_count(&pdf), 1);
    assert!(
        pdf.windows(14).any(|window| window == b"/Subtype/Image"),
        "the map"
    );
    // Without a tile, the sheet has no map.
    let empty = Server::start(Vec::new()).await;
    let offline = map::Tiles {
        sources: Sources::below(empty.base()),
        dir: dir.path().join("other-tiles"),
        ..tiles
    };
    let path = write(&prepared, &offline, &sheets, utc).await.unwrap();
    let pdf = std::fs::read(&path).unwrap();
    assert_eq!(pdf::tests::page_count(&pdf), 1);
    assert!(!pdf.windows(14).any(|window| window == b"/Subtype/Image"));
}

#[tokio::test]
async fn a_server_that_blocked_the_map_of_the_tui_gets_no_request_from_the_sheet() {
    if pdf::tests::menlo().is_none() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let (store, id) = store_with_ridge(dir.path());
    let prepared = prepare(&store, id).unwrap();
    let server = Server::start(vec![("/osm/", Reply::status(429))]).await;
    let tiles = map::Tiles {
        client: http::http_client(Duration::from_secs(5)).unwrap(),
        sources: Sources::below(server.base()),
        dir: dir.path().join("tiles"),
        look: Look::default(),
        blocked: Blocked::default(),
        offline: None,
    };
    let utc = &TimeZone::UTC;
    let sheets = dir.path().join("sheets");
    write(&prepared, &tiles, &sheets, utc).await.unwrap();
    let asked = server.requests().len();
    assert!(asked > 0);
    write(&prepared, &tiles, &sheets, utc).await.unwrap();
    assert_eq!(server.requests().len(), asked);
}
