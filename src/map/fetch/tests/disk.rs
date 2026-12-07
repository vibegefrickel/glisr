//! The faults of the disk and of the body: the fetch serves the tile and warns, or falls back to
//! the expired tile.

use super::*;

#[tokio::test]
async fn a_cache_that_cannot_be_read_or_written_still_serves_the_download() {
    let dir = tempfile::tempdir().unwrap();
    // A file stands where the column directory of the tile belongs.
    let column = TileFiles::of(dir.path(), MapLayer::OsmStandard, TILE)
        .picture
        .parent()
        .unwrap()
        .to_path_buf();
    std::fs::create_dir_all(column.parent().unwrap()).unwrap();
    std::fs::write(&column, "no directory").unwrap();
    let server = Server::start(vec![(PATH, Reply::ok(png("tile")))]).await;
    let fetched = fetch(server.base(), dir.path())
        .tile(MapLayer::OsmStandard, TILE, now())
        .await
        .unwrap();
    assert_eq!(fetched.bytes, png("tile"));
    assert!(fetched.downloaded);
    assert!(column.is_file());
}

#[tokio::test]
async fn a_304_serves_the_tile_even_when_the_expiry_cannot_be_written() {
    let dir = tempfile::tempdir().unwrap();
    let first = Server::start(vec![(PATH, Reply::ok(png("tile")))]).await;
    fetch(first.base(), dir.path())
        .tile(MapLayer::OsmStandard, TILE, now())
        .await
        .unwrap();
    let files = TileFiles::of(dir.path(), MapLayer::OsmStandard, TILE);
    std::fs::remove_file(&files.meta).unwrap();
    std::fs::create_dir(&files.meta).unwrap();
    let second = Server::start(vec![(PATH, Reply::status(304))]).await;
    let fetched = fetch(second.base(), dir.path())
        .tile(MapLayer::OsmStandard, TILE, later())
        .await
        .unwrap();
    assert_eq!(fetched.bytes, png("tile"));
    assert!(!fetched.downloaded);
    assert!(files.meta.is_dir());
}

#[tokio::test]
async fn a_cut_body_gives_the_expired_tile_or_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let cut = Server::start(vec![(
        PATH,
        Reply::ok(png("a long tile body")).cut_after(10),
    )])
    .await;
    let error = fetch(cut.base(), dir.path())
        .tile(MapLayer::OsmStandard, TILE, now())
        .await
        .unwrap_err();
    assert!(format!("{error:#}").contains("read "), "{error:#}");
    let good = Server::start(vec![(PATH, Reply::ok(png("tile")))]).await;
    fetch(good.base(), dir.path())
        .tile(MapLayer::OsmStandard, TILE, now())
        .await
        .unwrap();
    let fetched = fetch(cut.base(), dir.path())
        .tile(MapLayer::OsmStandard, TILE, later())
        .await
        .unwrap();
    assert_eq!(fetched.bytes, png("tile"));
    assert!(!fetched.downloaded);
}

#[test]
fn the_server_of_a_url_has_the_port_only_when_one_is_known() {
    assert_eq!(
        server_of("https://tile.example.org/{z}/{x}/{y}.png"),
        "tile.example.org:443"
    );
    assert_eq!(server_of("http://127.0.0.1:8080/x"), "127.0.0.1:8080");
    assert_eq!(server_of("glisr://tile.example.org/x"), "tile.example.org");
    assert_eq!(server_of("not a url"), "not a url");
}

#[tokio::test]
async fn a_cached_tile_that_is_no_picture_asks_the_server_again() {
    let server = Server::start(vec![(PATH, Reply::ok(png("new tile")))]).await;
    let dir = tempfile::tempdir().unwrap();
    // A short file after a crash, with a meta file that is still fresh.
    let fresh = Meta {
        expires: later(),
        etag: None,
        last_modified: None,
    };
    let files = TileFiles::of(dir.path(), MapLayer::OsmStandard, TILE);
    cache::write(&files, b"", &fresh).unwrap();
    let fetched = fetch(server.base(), dir.path())
        .tile(MapLayer::OsmStandard, TILE, now())
        .await
        .unwrap();
    assert_eq!(fetched.bytes, png("new tile"));
    assert!(fetched.downloaded);
}
