//! The fetch against the local test server and a temporary cache. No test asks a tile server.

use std::path::Path;

use super::*;
use crate::{
    http::{
        http_client,
        server::{Reply, Server},
    },
    model::MapLayer,
};

const TILE: TileId = TileId {
    zoom: 12,
    x: 2170,
    y: 1386,
};

/// The path of `TILE` below the test server.
const PATH: &str = "/osm/12/2170/1386.png";

fn now() -> Timestamp {
    "2026-11-26T10:00:00Z".parse().unwrap()
}

/// More than 7 days after `now`, so a tile without an expiry is old.
fn later() -> Timestamp {
    "2026-12-10T10:00:00Z".parse().unwrap()
}

fn fetch(base: &str, dir: &Path) -> TileFetch {
    let client = http_client(Duration::from_millis(500)).unwrap();
    TileFetch::new(
        client,
        Sources::below(base),
        dir.to_path_buf(),
        Blocked::default(),
    )
}

/// A base URL where no server listens.
async fn closed_base() -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    drop(listener);
    base
}

/// A tile body: the signature of a PNG file, then `text`. The fetch checks only the signature.
fn png(text: &str) -> Vec<u8> {
    [b"\x89PNG\r\n\x1a\n".as_slice(), text.as_bytes()].concat()
}

fn other(x: u32) -> TileId {
    TileId { x, ..TILE }
}

#[tokio::test]
async fn a_missing_tile_downloads_one_time_and_then_comes_from_the_cache() {
    let dir = tempfile::tempdir().unwrap();
    let server = Server::start(vec![(
        PATH,
        Reply::ok(png("tile")).header("ETag", "\"v1\""),
    )])
    .await;
    let first = fetch(server.base(), dir.path());
    let fetched = first
        .tile(MapLayer::OsmStandard, TILE, now())
        .await
        .unwrap();
    assert_eq!(fetched.bytes, png("tile"));
    assert!(fetched.downloaded);
    let again = fetch(server.base(), dir.path());
    let cached = again
        .tile(MapLayer::OsmStandard, TILE, now())
        .await
        .unwrap();
    assert_eq!(cached.bytes, png("tile"));
    assert!(!cached.downloaded);
    assert_eq!(server.requests(), [PATH]);
    let head = &server.heads()[0];
    assert!(head.contains("user-agent: glisr/"), "{head}");
    assert!(!head.contains("no-cache"), "{head}");
}

#[tokio::test]
async fn an_expired_tile_asks_with_its_validators_and_keeps_the_file_on_304() {
    for layer in MapLayer::ALL {
        asks_with_the_validators(layer).await;
    }
}

/// The cache headers and the conditional requests of the OSMF policy, for every layer.
async fn asks_with_the_validators(layer: MapLayer) {
    let path = format!("/{}/12/2170/1386.png", layer.key());
    let dir = tempfile::tempdir().unwrap();
    let first = Server::start(vec![(
        path.as_str(),
        Reply::ok(png("tile"))
            .header("ETag", "\"v1\"")
            .header("Last-Modified", "Wed, 25 Nov 2026 10:00:00 GMT"),
    )])
    .await;
    fetch(first.base(), dir.path())
        .tile(layer, TILE, now())
        .await
        .unwrap();
    let second = Server::start(vec![(
        path.as_str(),
        Reply::status(304).header("Cache-Control", "max-age=86400"),
    )])
    .await;
    let fetched = fetch(second.base(), dir.path())
        .tile(layer, TILE, later())
        .await
        .unwrap();
    assert_eq!(fetched.bytes, png("tile"));
    assert!(!fetched.downloaded);
    let head = &second.heads()[0];
    assert!(head.contains("if-none-match: \"v1\""), "{head}");
    assert!(
        head.contains("if-modified-since: wed, 25 nov 2026 10:00:00 gmt"),
        "{head}"
    );
    // The 304 gave a day of freshness, so the next view asks nothing.
    fetch(second.base(), dir.path())
        .tile(layer, TILE, later())
        .await
        .unwrap();
    assert_eq!(second.requests().len(), 1);
    let meta = cache::read(&TileFiles::of(dir.path(), layer, TILE))
        .unwrap()
        .unwrap()
        .meta
        .unwrap();
    assert_eq!(meta.etag.as_deref(), Some("\"v1\""));
}

#[tokio::test]
async fn without_an_answer_an_expired_tile_stands_in_and_a_missing_one_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let good = Server::start(vec![(PATH, Reply::ok(png("tile")))]).await;
    fetch(good.base(), dir.path())
        .tile(MapLayer::OsmStandard, TILE, now())
        .await
        .unwrap();
    let broken = Server::start(vec![("/", Reply::status(500))]).await;
    let fetch = fetch(broken.base(), dir.path());
    let fetched = fetch
        .tile(MapLayer::OsmStandard, TILE, later())
        .await
        .unwrap();
    assert_eq!(fetched.bytes, png("tile"));
    let error = fetch
        .tile(MapLayer::OsmStandard, other(1), later())
        .await
        .unwrap_err();
    assert!(
        format!("{error:#}").contains("HTTP status 500"),
        "{error:#}"
    );
    let missing = fetch
        .tile(MapLayer::CyclOsm, TILE, later())
        .await
        .unwrap_err();
    assert!(
        missing.to_string().contains("/cyclosm/12/2170/1386.png"),
        "{missing}"
    );
}

#[tokio::test]
async fn after_a_failed_connection_the_other_tiles_skip_the_network() {
    let dir = tempfile::tempdir().unwrap();
    let old = Meta {
        expires: now(),
        etag: None,
        last_modified: None,
    };
    let files = TileFiles::of(dir.path(), MapLayer::OsmStandard, TILE);
    cache::write(&files, b"old tile", &old).unwrap();
    let fetch = fetch(&closed_base().await, dir.path());
    let error = fetch
        .tile(MapLayer::OsmStandard, other(1), later())
        .await
        .unwrap_err();
    assert!(
        format!("{error:#}").contains("request http://"),
        "{error:#}"
    );
    let fetched = fetch
        .tile(MapLayer::OsmStandard, TILE, later())
        .await
        .unwrap();
    assert_eq!(fetched.bytes, b"old tile");
    let error = fetch
        .tile(MapLayer::OsmStandard, other(2), later())
        .await
        .unwrap_err();
    assert!(error.to_string().contains("no connection"), "{error}");
}

#[tokio::test]
async fn all_the_tiles_of_a_picture_count_the_downloads_and_the_errors() {
    let dir = tempfile::tempdir().unwrap();
    let server = Server::start(vec![
        ("/osm/12/1/1386.png", Reply::ok(png("one"))),
        ("/osm/12/2/1386.png", Reply::ok(png("two!"))),
    ])
    .await;
    let placed: Vec<Placed> = (1..=3)
        .map(|x| Placed {
            tile: other(x),
            left: i64::from(x) * 256,
            top: 0,
        })
        .collect();
    let tiles = fetch(server.base(), dir.path())
        .all(MapLayer::OsmStandard, &placed, now())
        .await;
    assert_eq!(tiles.arrived.len(), 2);
    assert_eq!(tiles.downloaded, 8 + 3 + 8 + 4);
    assert_eq!(tiles.errors.len(), 1);
    assert!(tiles.errors[0].contains("404"), "{}", tiles.errors[0]);
    let again = fetch(server.base(), dir.path())
        .all(MapLayer::OsmStandard, &placed[..2], now())
        .await;
    assert_eq!(again.downloaded, 0);
    assert_eq!(server.requests().len(), 3);
}

#[tokio::test]
async fn an_answer_that_is_no_png_does_not_go_into_the_cache() {
    let dir = tempfile::tempdir().unwrap();
    let portal = Server::start(vec![("/", Reply::ok("<html>Log in to the Wi-Fi</html>"))]).await;
    let fetch = fetch(portal.base(), dir.path());
    let error = fetch
        .tile(MapLayer::OsmStandard, TILE, now())
        .await
        .unwrap_err();
    assert!(error.to_string().contains("no PNG picture"), "{error}");
    let files = TileFiles::of(dir.path(), MapLayer::OsmStandard, TILE);
    assert_eq!(cache::read(&files).unwrap(), None);
}

#[tokio::test]
async fn a_blocked_status_stops_the_requests_of_that_server() {
    for status in [403, 418, 429] {
        let dir = tempfile::tempdir().unwrap();
        let server = Server::start(vec![("/osm/12/1/1386.png", Reply::status(status))]).await;
        let fetch = fetch(server.base(), dir.path());
        let error = fetch
            .tile(MapLayer::OsmStandard, other(1), now())
            .await
            .unwrap_err();
        assert!(error.to_string().contains(&status.to_string()), "{error}");
        let error = fetch
            .tile(MapLayer::OsmStandard, other(2), now())
            .await
            .unwrap_err();
        assert!(error.to_string().contains("blocks"), "{error}");
        assert_eq!(server.requests().len(), 1, "status {status}");
        // Another layer of the same server waits too.
        let error = fetch
            .tile(MapLayer::CyclOsm, other(2), now())
            .await
            .unwrap_err();
        assert!(error.to_string().contains("blocks"), "{error}");
        assert_eq!(server.requests().len(), 1, "status {status}");
    }
}

#[test]
fn the_wait_is_per_server_and_not_per_layer() {
    let blocked = Blocked::default();
    let wms = "https://geodienste.bfn.de/ogc/wms/schutzgebiet?LAYER=a";
    let other_layer = "https://geodienste.bfn.de/ogc/wms/schutzgebiet?LAYER=b";
    let elsewhere = "https://tile.openstreetmap.org/12/1/1.png";
    blocked.block(wms);
    assert!(blocked.blocks(other_layer));
    // The tiles of CyclOSM spread over the subdomains a, b and c, but the wait covers them all:
    // the fetch keys on `Sources::server`, which has no subdomain.
    let sources = Sources::default();
    let first = sources.url(MapLayer::CyclOsm, TileId { x: 0, y: 0, ..TILE });
    let second = sources.url(MapLayer::CyclOsm, TileId { x: 1, y: 0, ..TILE });
    assert!(first.starts_with("https://a."), "{first}");
    assert!(second.starts_with("https://b."), "{second}");
    let server = sources.server(MapLayer::CyclOsm);
    assert!(!server.contains("{s}"), "{server}");
    blocked.block(&server);
    assert!(blocked.blocks(&sources.server(MapLayer::CyclOsm)));
    assert!(blocked.blocks("https://tile-cyclosm.openstreetmap.fr/x"));
    let wms_server = sources.server(TileLayer::NoNight);
    assert_eq!(wms_server, sources.server(TileLayer::OtherAreas));
    assert!(!blocked.blocks(elsewhere));
    // A port makes another server.
    assert!(!blocked.blocks("https://geodienste.bfn.de:8443/x"));
}

#[tokio::test]
async fn a_blocked_layer_serves_the_cache_and_asks_again_after_the_wait() {
    let dir = tempfile::tempdir().unwrap();
    let old = Meta {
        expires: now(),
        etag: None,
        last_modified: None,
    };
    let files = TileFiles::of(dir.path(), MapLayer::OsmStandard, TILE);
    cache::write(&files, b"old tile", &old).unwrap();
    let server = Server::start(vec![
        ("/osm/12/1/1386.png", Reply::status(429)),
        (PATH, Reply::ok(png("new"))),
    ])
    .await;
    let blocked = Blocked::with_pause(Duration::from_millis(300));
    let client = http_client(Duration::from_millis(500)).unwrap();
    let fetch = TileFetch::new(
        client,
        Sources::below(server.base()),
        dir.path().to_path_buf(),
        blocked,
    );
    fetch
        .tile(MapLayer::OsmStandard, other(1), later())
        .await
        .unwrap_err();
    let stale = fetch
        .tile(MapLayer::OsmStandard, TILE, later())
        .await
        .unwrap();
    assert_eq!(stale.bytes, b"old tile");
    assert_eq!(server.requests().len(), 1);
    tokio::time::sleep(Duration::from_millis(350)).await;
    let fresh = fetch
        .tile(MapLayer::OsmStandard, TILE, later())
        .await
        .unwrap();
    assert!(fresh.downloaded);
}

#[tokio::test]
async fn the_wait_outlasts_one_picture() {
    let dir = tempfile::tempdir().unwrap();
    let server = Server::start(vec![("/osm/12/1/1386.png", Reply::status(429))]).await;
    let blocked = Blocked::default();
    let build = || {
        let client = http_client(Duration::from_millis(500)).unwrap();
        TileFetch::new(
            client,
            Sources::below(server.base()),
            dir.path().to_path_buf(),
            blocked.clone(),
        )
    };
    build()
        .tile(MapLayer::OsmStandard, other(1), now())
        .await
        .unwrap_err();
    build()
        .tile(MapLayer::OsmStandard, other(2), now())
        .await
        .unwrap_err();
    assert_eq!(server.requests().len(), 1);
}

#[tokio::test]
async fn a_picture_asks_for_the_same_tile_one_time() {
    let dir = tempfile::tempdir().unwrap();
    let server = Server::start(vec![(PATH, Reply::ok(png("tile")))]).await;
    let placed: Vec<Placed> = (0..4)
        .map(|index| Placed {
            tile: TILE,
            left: index * 256,
            top: 0,
        })
        .collect();
    let tiles = fetch(server.base(), dir.path())
        .all(MapLayer::OsmStandard, &placed, now())
        .await;
    assert_eq!(tiles.arrived.len(), 4);
    assert_eq!(tiles.downloaded, 12);
    assert_eq!(server.requests().len(), 1);
}
