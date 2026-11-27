//! The last forecast of each place, in `~/.cache/glisr/forecast/<id>.json`. The file holds the
//! fetch time (`Forecast::fetched_at`), so the TUI shows the cache at once and can mark it old.

use std::{path::PathBuf, time::Duration};

use anyhow::Context;
use tuilibr::files::{remove_stale_temps as sweep, write_atomic_unsynced};

use crate::{
    model::{Forecast, PlaceId},
    paths::Paths,
};

fn file(paths: &Paths, id: &PlaceId) -> PathBuf {
    paths.forecast_dir().join(format!("{}.json", id.as_str()))
}

/// Writes through a temp file and a rename, so a crash of the app never leaves a half file.
/// The write skips the `fsync`: the next fetch makes a file again that a crash of the system
/// cut short, and a fetch of many places then waits for no disk flush.
pub(crate) fn write(paths: &Paths, id: &PlaceId, forecast: &Forecast) -> anyhow::Result<()> {
    let target = file(paths, id);
    let text = serde_json::to_vec(forecast).context("serialize the forecast")?;
    write_atomic_unsynced(&target, &text, None)
        .with_context(|| format!("write {}", target.display()))
}

/// Deletes the cache file of a place that left the list. No file is fine.
pub(crate) fn remove(paths: &Paths, id: &PlaceId) -> anyhow::Result<()> {
    let path = file(paths, id);
    match std::fs::remove_file(&path) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
            Err(error).with_context(|| format!("remove {}", path.display()))
        }
        _ => Ok(()),
    }
}

/// No file is `None`. A file that does not parse is an error, and the caller fetches again.
pub(crate) fn read(paths: &Paths, id: &PlaceId) -> anyhow::Result<Option<Forecast>> {
    let path = file(paths, id);
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error).with_context(|| format!("read {}", path.display())),
    };
    serde_json::from_slice(&bytes)
        .map(Some)
        .with_context(|| format!("parse {}", path.display()))
}

/// Removes the temp files that a killed write left in the forecast folder. A missing folder is
/// fine, and any other failure only goes to the log.
pub(crate) fn remove_stale_temps(paths: &Paths, max_age: Duration) {
    let dir = paths.forecast_dir();
    match sweep(&dir, max_age) {
        Ok(count) if count > 0 => {
            tracing::info!(count, dir = %dir.display(), "removed stale temp files");
        }
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
            tracing::warn!(%error, dir = %dir.display(), "sweep of temp files failed");
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests;
