//! The step of `i` in the Routes tab after the read of the file: the join with the stored
//! adventure, outside the loop, and the stored track that the join saw. Before the save, the
//! loop compares that track with the store.

use std::hash::{DefaultHasher, Hash, Hasher};

use anyhow::{Context, Result};
use jiff::tz::TimeZone;

use super::{Join, Prepared, join};
use crate::{
    model::{Adventure, AdventureId, TrackKind},
    store::Store,
};

/// The file of `i` after the join: what the loop asks or saves.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Loaded {
    pub(crate) join: Join,
    /// The notes of the elevations, for the text after the save.
    pub(crate) notes: String,
    /// The adventure as the join saw it. The draft reads its region.
    pub(crate) adventure: Adventure,
    /// The stored track of the kind before the join.
    pub(crate) seen: Option<Seen>,
}

/// The stored track of a kind at one moment: its files and a hash of its GPX file. An append
/// of a known file name keeps the files, so only the hash shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Seen {
    file_names: Vec<String>,
    file_hash: u64,
}

impl Seen {
    /// The track of `kind` of the adventure `id` as the store has it now, or `None` without
    /// that track.
    pub(crate) fn now(store: &Store, id: AdventureId, kind: TrackKind) -> Result<Option<Self>> {
        Ok(store.track_files(id, kind)?.map(|(file_names, file)| Self {
            file_names,
            file_hash: hash(&file),
        }))
    }
}

/// The hash of a stored GPX file.
fn hash(file: &[u8]) -> u64 {
    let mut hasher = DefaultHasher::new();
    file.hash(&mut hasher);
    hasher.finish()
}

/// Takes the stored track of `kind`, loads the adventure `id` one time, then joins the file.
/// The read of the stored track comes before the load and the join, so a change in between
/// makes the comparison before the save fail and never saves an old join.
pub(crate) fn join_stored(
    store: &Store,
    id: AdventureId,
    kind: TrackKind,
    zone: &TimeZone,
    prepared: Prepared,
    notes: String,
) -> Result<Loaded> {
    let seen = Seen::now(store, id, kind)?;
    let adventure = store
        .adventures()?
        .into_iter()
        .find(|adventure| adventure.id == id)
        .context("the adventure is gone")?;
    let join = join(store, Some(&adventure), kind, zone, prepared)?;
    Ok(Loaded {
        join,
        notes,
        adventure,
        seen,
    })
}
