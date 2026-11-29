//! The downloads: a missing tile, an expired tile with its validators, and the tiles of a
//! picture.

use super::*;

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
async fn a_new_tile_drops_the_validators_of_the_old_tile() {
    let dir = tempfile::tempdir().unwrap();
    let first = Server::start(vec![(PATH, Reply::ok(png("old")).header("ETag", "\"v1\""))]).await;
    fetch(first.base(), dir.path())
        .tile(MapLayer::OsmStandard, TILE, now())
        .await
        .unwrap();
    let second = Server::start(vec![(
        PATH,
        Reply::ok(png("new")).header("Last-Modified", "Thu, 26 Nov 2026 10:00:00 GMT"),
    )])
    .await;
    let fetched = fetch(second.base(), dir.path())
        .tile(MapLayer::OsmStandard, TILE, later())
        .await
        .unwrap();
    assert!(fetched.downloaded);
    let meta = cache::read(&TileFiles::of(dir.path(), MapLayer::OsmStandard, TILE))
        .unwrap()
        .unwrap()
        .meta
        .unwrap();
    assert_eq!(meta.etag, None);
    assert_eq!(
        meta.last_modified.as_deref(),
        Some("Thu, 26 Nov 2026 10:00:00 GMT")
    );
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
