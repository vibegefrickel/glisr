//! The failures: a server without an answer, an answer that is no PNG, a blocked status and the
//! wait per server.

use super::*;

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
    cache::write(&files, &png("old tile"), &old).unwrap();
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
    assert_eq!(fetched.bytes, png("old tile"));
    let error = fetch
        .tile(MapLayer::OsmStandard, other(2), later())
        .await
        .unwrap_err();
    assert!(error.to_string().contains("no connection"), "{error}");
}

#[tokio::test]
async fn a_slow_tile_does_not_stop_the_other_tiles() {
    let dir = tempfile::tempdir().unwrap();
    // The fetch waits 500 ms for an answer, and the first tile takes longer.
    let server = Server::start(vec![
        (PATH, Reply::ok(png("slow")).delay(Duration::from_secs(2))),
        ("/osm/", Reply::ok(png("fast"))),
    ])
    .await;
    let fetch = fetch(server.base(), dir.path());
    let error = fetch
        .tile(MapLayer::OsmStandard, TILE, now())
        .await
        .unwrap_err();
    assert!(!error.to_string().contains("no connection"), "{error}");
    let fetched = fetch
        .tile(MapLayer::OsmStandard, other(1), now())
        .await
        .unwrap();
    assert_eq!(fetched.bytes, png("fast"));
    assert!(fetched.downloaded);
}

#[tokio::test]
async fn a_connection_that_stalls_sets_the_fetch_offline() {
    let dir = tempfile::tempdir().unwrap();
    // A listener with a backlog of 1 that never accepts: after one waiting connection, the
    // kernel does not answer the next connect, so it stalls.
    let socket = tokio::net::TcpSocket::new_v4().unwrap();
    socket.bind("127.0.0.1:0".parse().unwrap()).unwrap();
    let listener = socket.listen(1).unwrap();
    let address = listener.local_addr().unwrap();
    let waiting: Vec<_> = (0..2)
        .map(|_| tokio::spawn(tokio::net::TcpStream::connect(address)))
        .collect();
    tokio::time::sleep(Duration::from_millis(100)).await;
    let client =
        http_client_with_connect(Duration::from_secs(5), Duration::from_millis(300)).unwrap();
    let fetch = TileFetch::new(
        client,
        Sources::below(&format!("http://{address}")),
        dir.path().to_path_buf(),
        Blocked::default(),
    );
    let started = Instant::now();
    fetch
        .tile(MapLayer::OsmStandard, TILE, now())
        .await
        .unwrap_err();
    let error = fetch
        .tile(MapLayer::OsmStandard, other(1), now())
        .await
        .unwrap_err();
    assert!(error.to_string().contains("no connection"), "{error}");
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "{:?}",
        started.elapsed()
    );
    drop(waiting);
    drop(listener);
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
    let wms_server = sources.server(TileLayer::NatureReserves);
    assert_eq!(wms_server, sources.server(TileLayer::NationalParks));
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
    cache::write(&files, &png("old tile"), &old).unwrap();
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
    assert_eq!(stale.bytes, png("old tile"));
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
