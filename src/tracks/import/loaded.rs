//! The step of `:import` in the Routes tab after the read of the file: the join with the stored
//! adventure, outside the loop, and the stored track that the join saw. The save compares that
//! track with the store inside its transaction.

use anyhow::{Context, Result};
use jiff::tz::TimeZone;

use super::{Join, Prepared, join};
use crate::{
    model::{Adventure, AdventureId, TrackKind},
    store::{Seen, Store},
};

/// The file of `:import` after the join: what the loop asks or saves.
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

/// Takes the stored track of `kind`, loads the adventure `id` one time, then joins the file.
/// The read of the stored track comes before the load and the join, so a change in between
/// makes the comparison of the save fail and never saves an old join.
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
