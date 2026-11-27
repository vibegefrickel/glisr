//! The map task against the local test server and a temporary tile cache, and `gm` through the
//! store. No test asks a real tile server.

use std::{io::Cursor, time::Instant};

use image::{ImageFormat, Rgb, RgbImage};
use jiff::Timestamp;
use ratatui::{Terminal, backend::TestBackend};
use tuilibr::{
    frame::CellSize,
    terminal::{Palette, start::Start},
};

use super::*;
use crate::{
    http::server::{Reply, Server},
    map::MapSpec,
    tui::{
        clock::Clock,
        pictures::PictureCache,
        routes::{app::OVERLAY_PAUSE, draw},
        tabs::{Tab, TabBar},
    },
};

/// The cells of the tests: 8 × 16 pixels.
const CELL: CellSize = CellSize {
    width: 8,
    height: 16,
};

/// One green tile as a PNG file.
fn tile() -> Vec<u8> {
    let mut bytes = Vec::new();
    RgbImage::from_pixel(256, 256, Rgb([20, 160, 40]))
        .write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png)
        .unwrap();
    bytes
}

/// A session on the ridge, with its shapes, and the tiles of the test server.
async fn on_ridge(
    dir: &tempfile::TempDir,
    server: &Server,
) -> (Session, mpsc::UnboundedReceiver<Msg>) {
    let (mut session, mut messages) = session(dir);
    settle(&mut session, &mut messages).await;
    session.on_event(&key(KeyCode::Char('j')));
    settle(&mut session, &mut messages).await;
    assert_eq!(session.app.selected().unwrap().name, "Ridge");
    session.tiles.sources = Sources::below(server.base());
    (session, messages)
}

/// One draw of the Routes tab, then the start of the map task, as the loop does.
fn draw_and_load(session: &mut Session, pictures: &mut PictureCache) {
    let mut terminal = Terminal::new(TestBackend::new(100, 34)).unwrap();
    let clock = Clock {
        now: Timestamp::UNIX_EPOCH,
        zone: TimeZone::UTC,
    };
    let mut tabs = TabBar::new(Tab::Routes);
    terminal
        .draw(|frame| draw::draw(frame, &mut session.app, pictures, &clock, &mut tabs))
        .unwrap();
    session.load_map(Palette::default());
}

/// Waits for the end of the map task and hands it to the session.
async fn map_result(
    session: &mut Session,
    messages: &mut mpsc::UnboundedReceiver<Msg>,
    pictures: &mut PictureCache,
) -> (MapSpec, Result<(u32, u32), String>) {
    let message = tokio::time::timeout(Duration::from_secs(20), messages.recv())
        .await
        .unwrap()
        .unwrap();
    let Msg::MapRendered { spec, result } = message else {
        panic!("another message: {message:?}");
    };
    let size = result
        .as_ref()
        .map(|picture| picture.bitmap.dimensions())
        .map_err(Clone::clone);
    assert!(session.map_rendered(spec.clone(), result, pictures));
    (spec, size)
}

#[tokio::test]
async fn the_map_task_fetches_the_tiles_one_time_and_the_picture_goes_into_the_store() {
    let dir = tempfile::tempdir().unwrap();
    let server = Server::start(vec![
        ("/osm/", Reply::ok(tile())),
        ("/wms?", Reply::ok(tile())),
    ])
    .await;
    let (mut session, mut messages) = on_ridge(&dir, &server).await;
    let mut pictures = PictureCache::new(Start::for_kitty(CELL), true);
    draw_and_load(&mut session, &mut pictures);
    assert!(session.app.map.loading.is_some());
    // One task at a time: a second draw starts nothing.
    draw_and_load(&mut session, &mut pictures);
    let (spec, size) = map_result(&mut session, &mut messages, &mut pictures).await;
    assert_eq!(size, Ok((spec.frame.width, spec.frame.height)));
    assert_eq!(session.app.map.shown.as_ref(), Some(&spec));
    assert_eq!(session.app.map.loading, None);
    // The ridge lies in Germany: each tile also asks the two halves of the overlay of the BfN.
    assert!(spec.overlay);
    let requests = server.requests().len();
    assert_eq!(requests, 3 * spec.frame.tiles().len());
    let overlay = server
        .requests()
        .into_iter()
        .filter(|request| request.contains("REQUEST=GetMap") && request.contains("CRS=EPSG:3857"))
        .count();
    assert_eq!(overlay, 2 * spec.frame.tiles().len());
    assert!(dir.path().join("tiles/osm").is_dir());
    assert!(dir.path().join("tiles/bfn-no-night").is_dir());
    assert!(dir.path().join("tiles/bfn-areas").is_dir());
    // The same picture again takes every tile from the cache.
    session.app.map.shown = None;
    draw_and_load(&mut session, &mut pictures);
    let (_, again) = map_result(&mut session, &mut messages, &mut pictures).await;
    again.unwrap();
    assert_eq!(server.requests().len(), requests);
}

#[tokio::test]
async fn without_a_tile_the_map_keeps_the_braille_dots_and_the_error() {
    let dir = tempfile::tempdir().unwrap();
    let server = Server::start(Vec::new()).await;
    let (mut session, mut messages) = on_ridge(&dir, &server).await;
    let mut pictures = PictureCache::new(Start::for_kitty(CELL), true);
    draw_and_load(&mut session, &mut pictures);
    let (spec, size) = map_result(&mut session, &mut messages, &mut pictures).await;
    let error = size.unwrap_err();
    assert!(error.contains("HTTP status 404"), "{error}");
    assert_eq!(session.app.map.error_of(&spec), Some(error.as_str()));
    // The failed picture does not load again on each draw.
    draw_and_load(&mut session, &mut pictures);
    assert_eq!(session.app.map.loading, None);
    assert!(pictures.placed_map().is_none());
}

#[tokio::test]
async fn gm_stores_the_next_layer_and_keeps_the_cursor() {
    let dir = tempfile::tempdir().unwrap();
    let server = Server::start(Vec::new()).await;
    let (mut session, _messages) = on_ridge(&dir, &server).await;
    let ridge = session.app.selected().unwrap().id;
    session.on_event(&key(KeyCode::Char('g')));
    session.on_event(&key(KeyCode::Char('m')));
    assert_eq!(session.app.selected().unwrap().id, ridge);
    assert_eq!(
        session.app.selected().unwrap().map_layer,
        MapLayer::BasemapDe
    );
    assert_eq!(session.app.status.text, "map: basemap.de grey");
    let stored = session.store.adventures().unwrap();
    let stored = stored
        .iter()
        .find(|adventure| adventure.id == ridge)
        .unwrap();
    assert_eq!(stored.map_layer, MapLayer::BasemapDe);
    for next in [MapLayer::CyclOsm, MapLayer::OsmStandard] {
        session.on_event(&key(KeyCode::Char('g')));
        session.on_event(&key(KeyCode::Char('m')));
        assert_eq!(session.app.selected().unwrap().map_layer, next);
    }
    // An adventure that left the store keeps its layer, and the message row says why.
    rusqlite::Connection::open(Paths::below(dir.path()).database_file())
        .unwrap()
        .execute("DELETE FROM adventures WHERE id = ?1", [ridge.0])
        .unwrap();
    session.on_event(&key(KeyCode::Char('g')));
    session.on_event(&key(KeyCode::Char('m')));
    let error = session.app.status.error.clone().unwrap();
    assert!(
        error.starts_with("The map layer does not change"),
        "{error}"
    );
}

#[tokio::test]
async fn after_a_download_the_cache_keeps_its_cap() {
    let dir = tempfile::tempdir().unwrap();
    let server = Server::start(vec![("/osm/", Reply::ok(tile()))]).await;
    let (mut session, mut messages) = on_ridge(&dir, &server).await;
    // A cap of one byte keeps no tile, but the picture still comes.
    session.tiles.cap = 1;
    let retired = dir.path().join("tiles/opentopomap/12/2170");
    std::fs::create_dir_all(&retired).unwrap();
    std::fs::write(retired.join("1386.png"), tile()).unwrap();
    let mut pictures = PictureCache::new(Start::for_kitty(CELL), true);
    draw_and_load(&mut session, &mut pictures);
    let (_, size) = map_result(&mut session, &mut messages, &mut pictures).await;
    size.unwrap();
    // The trim runs after the message, so the test waits for it.
    let tiles = dir.path().join("tiles");
    let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    while !crate::map::cache::scan(&tiles).unwrap().is_empty() {
        assert!(
            tokio::time::Instant::now() < deadline,
            "the trim did not run"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(!dir.path().join("tiles/opentopomap").exists());
}

#[tokio::test]
async fn a_failing_overlay_asks_one_tile_and_then_waits() {
    let dir = tempfile::tempdir().unwrap();
    let server = Server::start(vec![("/osm/", Reply::ok(tile()))]).await;
    let (mut session, mut messages) = on_ridge(&dir, &server).await;
    let mut pictures = PictureCache::new(Start::for_kitty(CELL), true);
    draw_and_load(&mut session, &mut pictures);
    let (spec, size) = map_result(&mut session, &mut messages, &mut pictures).await;
    size.unwrap();
    assert!(spec.overlay);
    // The WMS answers 404: one request for the first tile of each half, and no more.
    let overlay = server
        .requests()
        .into_iter()
        .filter(|request| request.starts_with("/wms?"))
        .count();
    assert_eq!(overlay, 2);
    assert!(session.app.map.overlay_waits(Instant::now()));
    // The next picture leaves the overlay out until the pause ends.
    draw_and_load(&mut session, &mut pictures);
    let (next, _) = map_result(&mut session, &mut messages, &mut pictures).await;
    assert!(!next.overlay);
    assert!(
        !session
            .app
            .map
            .overlay_waits(Instant::now() + OVERLAY_PAUSE)
    );
}

#[tokio::test]
async fn a_half_of_the_overlay_that_loads_stays_and_starts_no_pause() {
    let dir = tempfile::tempdir().unwrap();
    // Only the layers of the "no night" half answer.
    let server = Server::start(vec![
        ("/osm/", Reply::ok(tile())),
        ("LAYERS=Naturschutzgebiete", Reply::ok(tile())),
    ])
    .await;
    let (mut session, mut messages) = on_ridge(&dir, &server).await;
    let mut pictures = PictureCache::new(Start::for_kitty(CELL), true);
    draw_and_load(&mut session, &mut pictures);
    let (spec, size) = map_result(&mut session, &mut messages, &mut pictures).await;
    size.unwrap();
    assert!(spec.overlay);
    let tiles = spec.frame.tiles().len();
    let requests = server.requests();
    let other = requests
        .iter()
        .filter(|request| request.contains("LAYERS=Naturparke"))
        .count();
    let no_night = requests
        .iter()
        .filter(|request| request.contains("LAYERS=Naturschutzgebiete"))
        .count();
    assert_eq!((other, no_night), (1, tiles));
    assert!(dir.path().join("tiles/bfn-no-night").is_dir());
    assert!(!dir.path().join("tiles/bfn-areas").exists());
    // The half that loaded stays: the overlay does not pause, and the next picture keeps it.
    assert!(!session.app.map.overlay_waits(Instant::now()));
    session.app.map.shown = None;
    draw_and_load(&mut session, &mut pictures);
    let (next, _) = map_result(&mut session, &mut messages, &mut pictures).await;
    assert!(next.overlay);
}
