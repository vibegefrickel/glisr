//! The file names, the expiry of the headers, the read and the write, and the cap.

use std::time::Duration;

use super::*;

const TILE: TileId = TileId {
    zoom: 12,
    x: 2170,
    y: 1386,
};

fn now() -> Timestamp {
    "2026-11-26T10:00:00Z".parse().unwrap()
}

fn meta(expires: &str) -> Meta {
    Meta {
        expires: expires.parse().unwrap(),
        etag: Some("\"tile-1\"".to_owned()),
        last_modified: None,
    }
}

fn entry(name: &str, bytes: u64, seconds: u64) -> Entry {
    Entry {
        files: vec![PathBuf::from(name)],
        bytes,
        accessed: SystemTime::UNIX_EPOCH + Duration::from_secs(seconds),
    }
}

/// Writes a tile of `bytes` bytes and sets its access time to `seconds` after the epoch.
fn tile_on_disk(dir: &Path, y: u32, bytes: usize, seconds: u64) -> TileFiles {
    let files = TileFiles::of(dir, MapLayer::OsmStandard, TileId { y, ..TILE });
    write(&files, &vec![7; bytes], &meta("2026-12-03T10:00:00Z")).unwrap();
    let time = SystemTime::UNIX_EPOCH + Duration::from_secs(seconds);
    for path in [&files.picture, &files.meta] {
        File::open(path)
            .unwrap()
            .set_times(FileTimes::new().set_accessed(time).set_modified(time))
            .unwrap();
    }
    files
}

#[test]
fn a_tile_has_its_layer_zoom_column_and_row_in_the_path() {
    let files = TileFiles::of(Path::new("/cache/tiles"), MapLayer::CyclOsm, TILE);
    assert_eq!(
        files.picture,
        PathBuf::from("/cache/tiles/cyclosm/12/2170/1386.png")
    );
    assert_eq!(
        files.meta,
        PathBuf::from("/cache/tiles/cyclosm/12/2170/1386.json")
    );
}

#[test]
fn max_age_comes_before_expires_and_no_cache_ends_at_once() {
    let expires = Some("Wed, 02 Dec 2026 10:00:00 GMT");
    assert_eq!(
        expiry(now(), Some("public, max-age=3600"), expires),
        "2026-11-26T11:00:00Z".parse().unwrap()
    );
    assert_eq!(
        expiry(now(), Some("public"), expires),
        "2026-12-02T10:00:00Z".parse().unwrap()
    );
    assert_eq!(expiry(now(), Some("No-Cache"), expires), now());
    assert_eq!(expiry(now(), Some("max-age=60, no-store"), None), now());
    assert_eq!(expiry(now(), Some("max-age=-5"), None), now());
}

#[test]
fn without_an_expiry_a_tile_stays_fresh_for_seven_days() {
    let week: Timestamp = "2026-12-03T10:00:00Z".parse().unwrap();
    assert_eq!(expiry(now(), None, None), week);
    assert_eq!(expiry(now(), Some("max-age=soon"), None), week);
}

#[test]
fn an_expires_that_does_not_parse_means_already_expired() {
    assert_eq!(expiry(now(), None, Some("0")), now());
    assert_eq!(expiry(now(), Some("public"), Some("-1")), now());
}

#[test]
fn a_written_tile_reads_back_fresh_until_its_expiry() {
    let dir = tempfile::tempdir().unwrap();
    let files = TileFiles::of(dir.path(), MapLayer::OsmStandard, TILE);
    assert_eq!(read(&files).unwrap(), None);
    write(&files, b"png", &meta("2026-11-27T10:00:00Z")).unwrap();
    let cached = read(&files).unwrap().unwrap();
    assert_eq!(cached.bytes, b"png");
    assert_eq!(
        cached.meta.as_ref().unwrap().etag.as_deref(),
        Some("\"tile-1\"")
    );
    assert!(cached.is_fresh(now()));
    assert!(!cached.is_fresh("2026-11-28T10:00:00Z".parse().unwrap()));
    write_meta(&files, &meta("2026-11-20T10:00:00Z")).unwrap();
    assert!(!read(&files).unwrap().unwrap().is_fresh(now()));
}

#[test]
fn a_tile_without_its_meta_file_counts_as_expired() {
    let dir = tempfile::tempdir().unwrap();
    let files = TileFiles::of(dir.path(), MapLayer::OsmStandard, TILE);
    write(&files, b"png", &meta("2026-11-27T10:00:00Z")).unwrap();
    fs::write(&files.meta, "{").unwrap();
    let cached = read(&files).unwrap().unwrap();
    assert_eq!(cached.meta, None);
    assert!(!cached.is_fresh(now()));
}

#[test]
fn a_read_sets_the_access_time() {
    let dir = tempfile::tempdir().unwrap();
    let files = tile_on_disk(dir.path(), 1, 10, 1000);
    read(&files).unwrap();
    let accessed = fs::metadata(&files.picture).unwrap().accessed().unwrap();
    assert!(accessed > SystemTime::UNIX_EPOCH + Duration::from_secs(1000));
}

#[test]
fn over_the_cap_the_oldest_access_goes_first() {
    let entries = vec![
        entry("new", 40, 300),
        entry("old", 30, 100),
        entry("middle", 30, 200),
    ];
    let names = |erased: Vec<Entry>| -> Vec<PathBuf> {
        erased.into_iter().flat_map(|entry| entry.files).collect()
    };
    assert!(over_cap(entries.clone(), 100).is_empty());
    assert_eq!(names(over_cap(entries.clone(), 99)), [PathBuf::from("old")]);
    assert_eq!(
        names(over_cap(entries.clone(), 40)),
        [PathBuf::from("old"), PathBuf::from("middle")]
    );
    assert_eq!(over_cap(entries, 0).len(), 3);
}

#[test]
fn the_trim_erases_both_files_of_the_oldest_tiles() {
    let dir = tempfile::tempdir().unwrap();
    let old = tile_on_disk(dir.path(), 1, 100, 1000);
    let middle = tile_on_disk(dir.path(), 2, 100, 2000);
    let new = tile_on_disk(dir.path(), 3, 100, 3000);
    let entries = scan(dir.path()).unwrap();
    assert_eq!(entries.len(), 3);
    let total: u64 = entries.iter().map(|entry| entry.bytes).sum();
    let trimmed = trim(dir.path(), total - 1).unwrap();
    assert_eq!(trimmed.tiles, 1);
    assert!(!old.picture.exists() && !old.meta.exists());
    assert!(middle.picture.exists() && new.picture.exists());
    assert_eq!(trim(dir.path(), total).unwrap(), Trimmed::default());
    // A directory with tiles stays. A directory without tiles goes, up to the cache directory.
    let column = middle.picture.parent().unwrap();
    assert!(column.exists());
    trim(dir.path(), 0).unwrap();
    assert!(!column.exists());
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
    assert!(dir.path().exists());
}

#[test]
fn a_missing_cache_directory_is_empty() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("tiles");
    assert!(scan(&missing).unwrap().is_empty());
    assert_eq!(trim(&missing, 0).unwrap(), Trimmed::default());
}

#[test]
fn a_file_that_goes_away_during_the_scan_is_skipped() {
    let dir = tempfile::tempdir().unwrap();
    let gone = fs::metadata(dir.path().join("gone.png"));
    assert!(unless_gone(gone).unwrap().is_none());
    assert_eq!(unless_gone(Ok(3)).unwrap(), Some(3));
    let denied = io::Error::from(io::ErrorKind::PermissionDenied);
    assert_eq!(
        unless_gone::<()>(Err(denied)).unwrap_err().kind(),
        io::ErrorKind::PermissionDenied
    );
}

#[test]
fn the_trim_erases_the_directories_of_the_retired_layers() {
    let dir = tempfile::tempdir().unwrap();
    let kept = tile_on_disk(dir.path(), 1, 100, 1000);
    let retired = dir.path().join("opentopomap/12/2170");
    fs::create_dir_all(&retired).unwrap();
    fs::write(retired.join("1386.png"), b"old").unwrap();
    assert_eq!(trim(dir.path(), u64::MAX).unwrap(), Trimmed::default());
    assert!(!dir.path().join("opentopomap").exists());
    assert!(kept.picture.exists() && kept.meta.exists());
    assert_eq!(scan(dir.path()).unwrap().len(), 1);
}

#[test]
fn a_path_that_is_no_file_is_an_error_and_not_a_missing_tile() {
    let dir = tempfile::tempdir().unwrap();
    let files = TileFiles::of(dir.path(), MapLayer::OsmStandard, TILE);
    fs::create_dir_all(&files.picture).unwrap();
    read(&files).unwrap_err();
    // A file where the column directory belongs: the write cannot create it.
    let blocked = tempfile::tempdir().unwrap();
    let files = TileFiles::of(blocked.path(), MapLayer::OsmStandard, TILE);
    let column = files.picture.parent().unwrap();
    fs::create_dir_all(column.parent().unwrap()).unwrap();
    fs::write(column, "file").unwrap();
    write(&files, b"png", &meta("2026-11-27T10:00:00Z")).unwrap_err();
}
