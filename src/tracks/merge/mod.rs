//! `glisr route merge`: the merge of two adventures. The tracks move or join, the links, the
//! notes and the dates combine, and the adventure `from` goes away. The command and `:merge`
//! of the Routes tab both call `merge`.

mod plan;

use std::io::{BufRead, Write};

use anyhow::{Context, Result, ensure};
use jiff::tz::TimeZone;

use super::{
    file, find_adventure,
    import::{Known, ask, days},
    matching::{self, percent},
    stats, stored_lines, summary,
};
use crate::{
    model::{Adventure, AdventureId, KeepPlanned, TrackDraft, TrackKind},
    store::Store,
};

/// Both adventures have a planned track, so the user picks the one that stays.
pub(crate) fn both_planned(from: &Adventure, into: &Adventure) -> bool {
    from.track(TrackKind::Planned).is_some() && into.track(TrackKind::Planned).is_some()
}

/// The share of the recording on each planned track that a merge can keep, in whole percent.
/// `None` when that choice pairs no planned track with a tracked track of the other adventure.
/// `keep_from` counts only when both adventures have a planned track.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Overlaps {
    pub(crate) keep_into: Option<u32>,
    pub(crate) keep_from: Option<u32>,
}

/// The question of `:merge` and of `glisr route merge`. The share of the recording on the plan
/// shows a doubtful pair before `y`. When both adventures have a planned track, the question names
/// the plan of each choice.
pub(crate) fn question(from: &str, into: &str, both_planned: bool, overlaps: Overlaps) -> String {
    let near = matching::NEAR_LINE_M;
    let shares = if both_planned {
        let named = [(overlaps.keep_into, into), (overlaps.keep_from, from)]
            .into_iter()
            .filter_map(|(share, name)| Some(format!("{} % on the plan of \"{name}\"", share?)))
            .collect::<Vec<_>>();
        if named.is_empty() {
            String::new()
        } else {
            format!(
                " Within {near} m, the recording lies {}.",
                named.join(" and ")
            )
        }
    } else {
        overlaps.keep_into.map_or_else(String::new, |share| {
            format!(" Within {near} m, the recording lies {share} % on the plan.")
        })
    };
    format!("Merge \"{from}\" into \"{into}\"? \"{from}\" goes away.{shares}")
}

/// The share of the recording on the plan for each choice of the planned track.
pub(crate) fn overlaps(store: &Store, from: &Adventure, into: &Adventure) -> Result<Overlaps> {
    let keep_from = if both_planned(from, into) {
        overlap(store, from, into, KeepPlanned::From)?
    } else {
        None
    };
    Ok(Overlaps {
        keep_into: overlap(store, from, into, KeepPlanned::Into)?,
        keep_from,
    })
}

/// The share in percent of the tracked lines of both adventures on the planned line that `keep`
/// keeps. `None` when the merge pairs no planned track with a tracked track of the other
/// adventure.
fn overlap(
    store: &Store,
    from: &Adventure,
    into: &Adventure,
    keep: KeepPlanned,
) -> Result<Option<u32>> {
    let Some((planned, tracked)) = plan::pairing(from, into, keep) else {
        return Ok(None);
    };
    let Some(planned) = stored_lines(store, planned, TrackKind::Planned)? else {
        return Ok(None);
    };
    let mut recorded = Vec::new();
    for id in tracked {
        recorded.extend(stored_lines(store, id, TrackKind::Tracked)?.unwrap_or_default());
    }
    Ok(Some(percent(matching::share_near(&recorded, &planned))))
}

/// Merges `from` into `into` in one transaction and returns the id of `into`. `keep` picks the
/// planned track when both have one. `zone` gives the days of a joined tracked track.
pub(crate) fn merge(
    store: &Store,
    from: &Adventure,
    into: &Adventure,
    keep: KeepPlanned,
    zone: &TimeZone,
) -> Result<AdventureId> {
    let mut merge = plan::plan(from, into, keep);
    // The hashes come before the read of the files in `joined`, so a write in between stops the
    // merge in the store.
    merge.seen_from.file_hashes = store.file_hashes(from.id)?;
    merge.seen_into.file_hashes = store.file_hashes(into.id)?;
    if plan::joins(from, into) {
        merge.joined = Some(joined(store, from, into, zone)?);
    }
    store.merge_adventures(&merge)
}

/// `glisr route merge <from> <into>`: asks `y` first, and asks for the planned track when both
/// adventures have one.
pub(crate) fn run(
    store: &Store,
    from: &str,
    into: &str,
    zone: &TimeZone,
    input: &mut impl BufRead,
    output: &mut impl Write,
) -> Result<()> {
    let adventures = store.adventures()?;
    let from = find_adventure(&adventures, from)?;
    let into = find_adventure(&adventures, into)?;
    ensure!(
        from.id != into.id,
        "\"{}\" cannot merge into itself, give two adventures",
        from.name
    );
    // An unreadable planned file must not stop the merge, which does not need it.
    let overlaps = overlaps(store, from, into).unwrap_or_else(|error| {
        tracing::warn!(error = %error, "read the overlap of a merge");
        Overlaps::default()
    });
    let both = both_planned(from, into);
    let question = question(&from.name, &into.name, both, overlaps);
    if !ask(&question, input, output)? {
        writeln!(output, "Nothing merged.")?;
        return Ok(());
    }
    let mut keep = KeepPlanned::Into;
    if both {
        let question = format!(
            "Both have a planned track. Keep the one of \"{}\" instead of \"{}\"?",
            from.name, into.name
        );
        if ask(&question, input, output)? {
            keep = KeepPlanned::From;
        }
    }
    let id = merge(store, from, into, keep, zone)?;
    report(store, &from.name, id, output)
}

/// The tracked track with the segments of both, `into` first. A segment of `from` that `into`
/// has already stays out, as in the import. The stats cover all segments, and the source of
/// `into` stays.
fn joined(
    store: &Store,
    from: &Adventure,
    into: &Adventure,
    zone: &TimeZone,
) -> Result<TrackDraft> {
    let stored = |adventure: &Adventure| -> Result<gpx::Gpx> {
        let bytes = store
            .track_file(adventure.id, TrackKind::Tracked)?
            .with_context(|| format!("the tracked track of \"{}\" is gone", adventure.name))?;
        file::read(&bytes)
    };
    let names = |adventure: &Adventure| {
        adventure
            .track(TrackKind::Tracked)
            .map_or_else(Vec::new, |track| track.file_names.clone())
    };
    let kept = stored(into)?;
    let source = file::source(&kept);
    let mut file_names = names(into);
    // `from` can hold several files, so a segment without a time is known only when `into` has
    // every file of `from`. The import adds one file, so its rule needs one known name.
    let from_names = names(from);
    let all_known = from_names.iter().all(|name| file_names.contains(name));
    let known = Known::new(
        &kept,
        &file_names,
        if all_known { &from_names } else { &[] },
    );
    let from_file = stored(from)?;
    let spans = file::spans(&from_file);
    let added = file::retain_lines(from_file, |span| !known.has(span));
    let gpx = file::append(known.outgrown(kept, &spans), added);
    let segments = file::segments(&gpx);
    let stats = stats::of_segments(&segments, true).context("the joined track has no points")?;
    for name in from_names {
        if !file_names.contains(&name) {
            file_names.push(name);
        }
    }
    Ok(TrackDraft {
        kind: TrackKind::Tracked,
        source,
        file_names,
        gpx: file::write(&gpx)?,
        stats,
        days: days(&segments, zone),
        region: None,
        link: None,
    })
}

/// The report on stdout: the merged adventure and the stats of its tracks.
fn report(store: &Store, from: &str, id: AdventureId, output: &mut impl Write) -> Result<()> {
    let adventures = store.adventures()?;
    let adventure = adventures
        .iter()
        .find(|adventure| adventure.id == id)
        .context("the merged adventure is gone")?;
    writeln!(
        output,
        "Merged \"{from}\" into the adventure {} \"{}\".",
        id.0, adventure.name
    )?;
    for track in &adventure.tracks {
        writeln!(output, "  {}: {}", track.kind.key(), summary(&track.stats))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
