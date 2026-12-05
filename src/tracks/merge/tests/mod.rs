//! The merge of two adventures: the pure plan (`plan.rs`) and the command on a store below a
//! tempdir with the invented fixtures (`run.rs`).

mod overlap;
mod plan;
mod run;

use std::path::PathBuf;

use jiff::tz::TimeZone;
use tempfile::TempDir;

use super::{days, file, stats};
use crate::{
    model::{Adventure, AdventureId, AdventureTarget, TrackDraft, TrackKind},
    paths::Paths,
    store::Store,
};

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("src/tracks/fixtures")
        .join(name)
}

/// A track of a fixture under another file name, as the import gives it.
fn draft(fixture_name: &str, kind: TrackKind, file_name: &str) -> TrackDraft {
    let bytes = std::fs::read(fixture(fixture_name)).unwrap();
    let gpx = file::read(&bytes).unwrap();
    let segments = file::segments(&gpx);
    let timed = kind == TrackKind::Tracked;
    TrackDraft {
        kind,
        source: file::source(&gpx),
        file_names: vec![file_name.to_owned()],
        gpx: bytes,
        stats: stats::of_segments(&segments, timed).unwrap(),
        days: if timed {
            days(&segments, &TimeZone::UTC)
        } else {
            Vec::new()
        },
        region: None,
        link: None,
    }
}

/// A store below a tempdir. The directory goes away when the value drops.
struct Bench {
    _directory: TempDir,
    store: Store,
}

impl Bench {
    fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let store = Store::open(Paths::below(directory.path()).database_file()).unwrap();
        Self {
            _directory: directory,
            store,
        }
    }

    /// Saves a track into a new adventure with `name`, or into the adventure of that name.
    fn save(&self, name: &str, track: &TrackDraft) -> AdventureId {
        let known = self
            .adventures()
            .into_iter()
            .find(|adventure| adventure.name == name);
        let target = known.map_or_else(
            || AdventureTarget::New(name.to_owned()),
            |adventure| AdventureTarget::Existing(adventure.id),
        );
        self.store.save_track(&target, track).unwrap()
    }

    fn adventures(&self) -> Vec<Adventure> {
        self.store.adventures().unwrap()
    }

    fn adventure(&self, id: AdventureId) -> Adventure {
        self.adventures()
            .into_iter()
            .find(|adventure| adventure.id == id)
            .unwrap()
    }

    /// Runs `glisr route merge` with the typed answers. Returns the result and the output.
    fn run(&self, from: &str, into: &str, typed: &str) -> (anyhow::Result<()>, String) {
        let mut output = Vec::new();
        let result = super::run(
            &self.store,
            from,
            into,
            &TimeZone::UTC,
            &mut typed.as_bytes(),
            &mut output,
        );
        (result, String::from_utf8(output).unwrap())
    }
}
