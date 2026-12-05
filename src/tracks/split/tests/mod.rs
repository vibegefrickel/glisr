//! The split of an adventure: the pure plan (`plan.rs`) and the command on a store below a
//! tempdir with the invented fixtures (`run.rs`).

mod plan;
mod run;

use std::path::PathBuf;

use jiff::tz::TimeZone;
use tempfile::TempDir;

use super::{file, import::days};
use crate::{
    model::{Adventure, AdventureId, AdventureTarget, TrackDraft, TrackKind},
    paths::Paths,
    store::Store,
    tracks::stats,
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
        region: Some("Example Village".to_owned()),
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

    /// The adventure "Ridge" with the planned track of `t123456789_ridge-trail.gpx` and the
    /// tracked track of `t987654321_ridge-tour.gpx`.
    fn both_tracks(&self) -> AdventureId {
        let planned = draft(
            "planned.gpx",
            TrackKind::Planned,
            "t123456789_ridge-trail.gpx",
        );
        let id = self
            .store
            .save_track(&AdventureTarget::New("Ridge".to_owned()), &planned)
            .unwrap();
        let tracked = draft(
            "tracked_days.gpx",
            TrackKind::Tracked,
            "t987654321_ridge-tour.gpx",
        );
        self.store
            .save_track(&AdventureTarget::Existing(id), &tracked)
            .unwrap();
        id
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

    /// Runs `glisr route split` with the typed answers. Returns the result and the output.
    fn run(
        &self,
        query: &str,
        kind: TrackKind,
        yes: bool,
        typed: &str,
    ) -> (anyhow::Result<()>, String) {
        let mut output = Vec::new();
        let result = super::run(
            &self.store,
            query,
            kind,
            yes,
            &TimeZone::UTC,
            &mut typed.as_bytes(),
            &mut output,
        );
        (result, String::from_utf8(output).unwrap())
    }
}
