//! `glisr route split`: one track of an adventure with both tracks moves into a new adventure.
//! The POIs, the areas and their marks belong to the track and move with it. The command and
//! `:split` of the Routes tab both call `split`.

mod plan;

use std::io::{BufRead, Write};

use anyhow::{Context, Result};
use jiff::tz::TimeZone;

use self::plan::Moved;
pub(crate) use self::plan::{name, refusal};
use super::{file, find_adventure, import, summary};
use crate::{
    model::{Adventure, AdventureId, AdventureSplit, TrackKind},
    store::{Shown, Store},
};

/// Moves the track of `kind` of the adventure `id` into a new adventure in one transaction, and
/// returns the id of the new adventure. `zone` gives the days of a tracked track.
pub(crate) fn split(
    store: &Store,
    shown: impl Into<Shown>,
    kind: TrackKind,
    zone: &TimeZone,
) -> Result<AdventureId> {
    let Shown { id, name } = shown.into();
    let adventures = store.adventures()?;
    let adventure = adventures
        .iter()
        .find(|adventure| adventure.id == id)
        .with_context(|| format!("the adventure {} is gone", id.0))?;
    // SQLite gives the id of a removed adventure to the next new one.
    if let Some(name) = name {
        anyhow::ensure!(
            adventure.name == name,
            "the adventure {name} changed outside glisr"
        );
    }
    store.split_adventure(&prepare(store, adventure, kind, zone)?)
}

/// The question of `:split` and of `glisr route split`.
pub(crate) fn question(adventure: &str, kind: TrackKind, name: &str) -> String {
    format!(
        "Move the {} track of \"{adventure}\" into a new adventure \"{name}\"?",
        kind.key()
    )
}

/// `glisr route split <adventure> --planned|--tracked`: asks `y` first, unless `yes` is set.
pub(crate) fn run(
    store: &Store,
    query: &str,
    kind: TrackKind,
    yes: bool,
    zone: &TimeZone,
    input: &mut impl BufRead,
    output: &mut impl Write,
) -> Result<()> {
    let adventures = store.adventures()?;
    let adventure = find_adventure(&adventures, query)?;
    let split = prepare(store, adventure, kind, zone)?;
    let question = question(&adventure.name, kind, &split.name);
    if !yes && !import::ask(&question, input, output)? {
        writeln!(output, "Nothing split.")?;
        return Ok(());
    }
    let id = store.split_adventure(&split)?;
    report(store, &adventure.name, kind, id, output)
}

/// The split with the days of a tracked track, which need its GPX file.
fn prepare(
    store: &Store,
    adventure: &Adventure,
    kind: TrackKind,
    zone: &TimeZone,
) -> Result<AdventureSplit> {
    if refusal(adventure).is_some() {
        return plan::plan(adventure, kind, &Moved::default());
    }
    let bytes = store
        .track_file(adventure.id, kind)?
        .with_context(|| format!("the {} track of \"{}\" is gone", kind.key(), adventure.name))?;
    let gpx = file::read(&bytes)?;
    let moved = Moved {
        days: match kind {
            TrackKind::Planned => Vec::new(),
            TrackKind::Tracked => import::days(&file::segments(&gpx), zone),
        },
        link: file::outdooractive_link(&gpx),
        file_hash: Store::file_hash(&bytes),
    };
    plan::plan(adventure, kind, &moved)
}

/// The report on stdout: the new adventure and the stats of its track.
fn report(
    store: &Store,
    from: &str,
    kind: TrackKind,
    id: AdventureId,
    output: &mut impl Write,
) -> Result<()> {
    let adventures = store.adventures()?;
    let adventure = adventures
        .iter()
        .find(|adventure| adventure.id == id)
        .context("the new adventure is gone")?;
    writeln!(
        output,
        "Moved the {} track of \"{from}\" into the adventure {} \"{}\".",
        kind.key(),
        id.0,
        adventure.name
    )?;
    for track in &adventure.tracks {
        writeln!(output, "  {}: {}", track.kind.key(), summary(&track.stats))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
