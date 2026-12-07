//! The tile cache on the disk: `<layer>/<z>/<x>/<y>.png`, and beside it `<y>.json` with the
//! expiry and the validators of the server. A fresh tile needs no request. An expired tile asks
//! the server with `If-None-Match` or `If-Modified-Since`.
//!
//! The cache has a cap. Above it, `trim` erases the tiles with the oldest access time. A read
//! of a tile sets its access time, because a file system can skip that update.

#[cfg(test)]
mod tests;

use std::{
    fs::{self, File, FileTimes},
    io,
    path::{Path, PathBuf},
    time::SystemTime,
};

use jiff::{SignedDuration, Timestamp};
use serde::{Deserialize, Serialize};

use super::layer::TileLayer;
use super::tiles::TileId;
use crate::model::MapLayer;

/// The time that a tile stays fresh when the server gives no expiry. The OSMF tile policy asks
/// for 7 days at least.
const DEFAULT_LIFETIME: SignedDuration = SignedDuration::from_hours(7 * 24);

/// The two files of one tile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TileFiles {
    pub(crate) picture: PathBuf,
    pub(crate) meta: PathBuf,
}

impl TileFiles {
    /// The files of `tile` of `layer` below `dir`.
    pub(crate) fn of(dir: &Path, layer: impl Into<TileLayer>, tile: TileId) -> Self {
        let column = dir
            .join(layer.into().key())
            .join(tile.zoom.to_string())
            .join(tile.x.to_string());
        Self {
            picture: column.join(format!("{}.png", tile.y)),
            meta: column.join(format!("{}.json", tile.y)),
        }
    }
}

/// What the server said about a tile: until when it is fresh, and its validators.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Meta {
    pub(crate) expires: Timestamp,
    pub(crate) etag: Option<String>,
    pub(crate) last_modified: Option<String>,
}

/// A tile of the cache.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Cached {
    pub(crate) bytes: Vec<u8>,
    /// `None` when the meta file is missing or does not parse. Then the tile counts as expired.
    pub(crate) meta: Option<Meta>,
}

impl Cached {
    /// `true` while the expiry of the server lies after `now`.
    pub(crate) fn is_fresh(&self, now: Timestamp) -> bool {
        self.meta.as_ref().is_some_and(|meta| meta.expires > now)
    }
}

/// The end of the freshness of an answer at `now`. `Cache-Control: max-age` comes first, then
/// `Expires`. `no-cache`, `no-store` and an `Expires` that does not parse end it at once.
/// Without both headers, a tile stays fresh for 7 days.
pub(crate) fn expiry(
    now: Timestamp,
    cache_control: Option<&str>,
    expires: Option<&str>,
) -> Timestamp {
    let directives = cache_control.unwrap_or_default().split(',').map(str::trim);
    let mut max_age = None;
    for directive in directives {
        let lower = directive.to_ascii_lowercase();
        if lower == "no-cache" || lower == "no-store" {
            return now;
        }
        if let Some(seconds) = lower.strip_prefix("max-age=") {
            max_age = seconds.trim_matches('"').parse::<i64>().ok();
        }
    }
    if let Some(seconds) = max_age {
        return now
            .saturating_add(SignedDuration::from_secs(seconds.max(0)))
            .unwrap_or(now);
    }
    // RFC 9111 (5.3): an `Expires` that does not parse, such as `0`, means "already expired".
    let Some(text) = expires else {
        return now.saturating_add(DEFAULT_LIFETIME).unwrap_or(now);
    };
    jiff::fmt::rfc2822::parse(text.trim()).map_or(now, |zoned| zoned.timestamp())
}

/// Reads a tile of the cache and sets its access time. `None` when the picture is missing.
pub(crate) fn read(files: &TileFiles) -> io::Result<Option<Cached>> {
    let bytes = match fs::read(&files.picture) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    let meta = fs::read(&files.meta)
        .ok()
        .and_then(|text| serde_json::from_slice(&text).ok());
    if let Err(error) = touch(&files.picture) {
        tracing::debug!(%error, "tile touch failed");
    }
    Ok(Some(Cached { bytes, meta }))
}

/// Writes the picture and the meta file of a tile. A new picture replaces the old one whole.
pub(crate) fn write(files: &TileFiles, bytes: &[u8], meta: &Meta) -> io::Result<()> {
    // The atomic write creates the folders.
    tuilibr::files::write_atomic_unsynced(&files.picture, bytes, None)?;
    write_meta(files, meta)
}

/// Writes only the meta file, after the server answered `304 Not Modified`.
pub(crate) fn write_meta(files: &TileFiles, meta: &Meta) -> io::Result<()> {
    let text = serde_json::to_vec(meta).map_err(io::Error::other)?;
    tuilibr::files::write_atomic_unsynced(&files.meta, &text, None)
}

/// Sets the access time of `path` to now.
fn touch(path: &Path) -> io::Result<()> {
    File::open(path)?.set_times(FileTimes::new().set_accessed(SystemTime::now()))
}

/// One tile on the disk for the cap: its files, their bytes and the last access.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Entry {
    pub(crate) files: Vec<PathBuf>,
    pub(crate) bytes: u64,
    pub(crate) accessed: SystemTime,
}

/// The entries to erase so the rest fits `cap` bytes: the oldest access time first.
pub(crate) fn over_cap(mut entries: Vec<Entry>, cap: u64) -> Vec<Entry> {
    let mut total: u64 = entries.iter().map(|entry| entry.bytes).sum();
    entries.sort_by_key(|entry| entry.accessed);
    entries
        .into_iter()
        .take_while(|entry| {
            let erase = total > cap;
            total = total.saturating_sub(entry.bytes);
            erase
        })
        .collect()
}

/// `None` for a file or a directory that went away. A trim or an atomic write can remove a file
/// between the read of its directory and the read of its metadata.
fn unless_gone<T>(result: io::Result<T>) -> io::Result<Option<T>> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// The tiles below `dir`. The files of one tile share their path without the extension. The
/// newest access time of the files counts. A file that goes away during the scan is not part
/// of the result.
pub(crate) fn scan(dir: &Path) -> io::Result<Vec<Entry>> {
    let mut tiles: std::collections::BTreeMap<PathBuf, Entry> = std::collections::BTreeMap::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(next) = pending.pop() {
        let Some(listing) = unless_gone(fs::read_dir(&next))? else {
            continue;
        };
        for item in listing {
            let item = item?;
            let Some(metadata) = unless_gone(item.metadata())? else {
                continue;
            };
            let path = item.path();
            if metadata.is_dir() {
                pending.push(path);
                continue;
            }
            let accessed = metadata
                .accessed()
                .or_else(|_| metadata.modified())
                .unwrap_or(SystemTime::UNIX_EPOCH);
            let entry = tiles.entry(path.with_extension("")).or_insert(Entry {
                files: Vec::new(),
                bytes: 0,
                accessed,
            });
            entry.files.push(path);
            entry.bytes += metadata.len();
            entry.accessed = entry.accessed.max(accessed);
        }
    }
    Ok(tiles.into_values().collect())
}

/// What `trim` erased.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Trimmed {
    pub(crate) tiles: usize,
    pub(crate) bytes: u64,
}

/// Erases the directories of the retired layers, then the tiles with the oldest access time
/// until the cache fits `cap` bytes. A file that is gone already counts as erased.
pub(crate) fn trim(dir: &Path, cap: u64) -> io::Result<Trimmed> {
    for key in MapLayer::RETIRED_KEYS {
        unless_gone(fs::remove_dir_all(dir.join(key)))?;
    }
    let mut trimmed = Trimmed::default();
    for entry in over_cap(scan(dir)?, cap) {
        for file in &entry.files {
            unless_gone(fs::remove_file(file))?;
            remove_empty_parents(dir, file);
        }
        trimmed.tiles += 1;
        trimmed.bytes += entry.bytes;
    }
    Ok(trimmed)
}

/// Removes each directory between `file` and `dir` that is empty now, so the scan does not walk
/// thousands of empty directories. A directory with files stays, and `remove_dir` says so.
fn remove_empty_parents(dir: &Path, file: &Path) {
    let parents = file.ancestors().skip(1);
    for parent in parents.take_while(|parent| *parent != dir && parent.starts_with(dir)) {
        if fs::remove_dir(parent).is_err() {
            break;
        }
    }
}
