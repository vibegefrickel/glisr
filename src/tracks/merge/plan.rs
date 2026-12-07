//! The pure part of a merge: what happens to each kind of track, the joined notes, the widened
//! dates with the parts of both and the status.

use crate::model::{
    Adventure, AdventureId, AdventureMerge, KeepPlanned, MergeSeen, Status, TrackKind, joined,
};

/// The merge of `from` into `into` without the joined tracked track, which needs the GPX files.
pub(crate) fn plan(from: &Adventure, into: &Adventure, keep: KeepPlanned) -> AdventureMerge {
    let ranges = joined([from.ranges(), into.ranges()].concat());
    let (start_date, end_date) = (
        ranges.first().map(|&(start, _)| start),
        ranges.last().map(|&(_, end)| end),
    );
    AdventureMerge {
        from: from.id,
        into: into.id,
        moves: moves(from, into, keep),
        joined: None,
        notes: joined_text(&into.notes, &from.notes),
        post_notes: joined_text(&into.post_notes, &from.post_notes),
        start_date,
        end_date,
        // One joined range keeps only the span, and a gap gives a trip in parts.
        parts: if ranges.len() < 2 { Vec::new() } else { ranges },
        status: status(from, into),
        seen_from: MergeSeen::of(from),
        seen_into: MergeSeen::of(into),
    }
}

/// Both adventures have a tracked track, so their segments join.
pub(crate) fn joins(from: &Adventure, into: &Adventure) -> bool {
    has(from, TrackKind::Tracked) && has(into, TrackKind::Tracked)
}

/// The adventure of the planned track that `keep` keeps, and the adventures with a tracked
/// track. `None` unless a tracked track comes from the other adventure, because only then does
/// the merge pair two tracks.
pub(crate) fn pairing(
    from: &Adventure,
    into: &Adventure,
    keep: KeepPlanned,
) -> Option<(AdventureId, Vec<AdventureId>)> {
    let order = match keep {
        KeepPlanned::Into => [into, from],
        KeepPlanned::From => [from, into],
    };
    let planned = order
        .into_iter()
        .find(|adventure| has(adventure, TrackKind::Planned))?;
    let tracked: Vec<AdventureId> = [into, from]
        .into_iter()
        .filter(|adventure| has(adventure, TrackKind::Tracked))
        .map(|adventure| adventure.id)
        .collect();
    tracked
        .iter()
        .any(|id| *id != planned.id)
        .then_some((planned.id, tracked))
}

/// A track of `from` moves if `into` has none of its kind. A planned track also moves if the
/// user keeps the planned track of `from`. A tracked track of both joins instead.
fn moves(from: &Adventure, into: &Adventure, keep: KeepPlanned) -> Vec<TrackKind> {
    let planned = has(from, TrackKind::Planned)
        && (!has(into, TrackKind::Planned) || keep == KeepPlanned::From);
    let tracked = has(from, TrackKind::Tracked) && !has(into, TrackKind::Tracked);
    [(planned, TrackKind::Planned), (tracked, TrackKind::Tracked)]
        .into_iter()
        .filter_map(|(moved, kind)| moved.then_some(kind))
        .collect()
}

fn has(adventure: &Adventure, kind: TrackKind) -> bool {
    adventure.track(kind).is_some()
}

/// Two texts with an empty line between them, `into` first. An empty text adds nothing.
fn joined_text(into: &str, from: &str) -> String {
    match (into.trim().is_empty(), from.trim().is_empty()) {
        (_, true) => into.to_owned(),
        (true, false) => from.to_owned(),
        (false, false) => format!("{}\n\n{}", into.trim_end(), from.trim_start()),
    }
}

/// The trip happened if one of the two adventures is `done`.
fn status(from: &Adventure, into: &Adventure) -> Status {
    if from.status == Status::Done || into.status == Status::Done {
        Status::Done
    } else {
        Status::Planned
    }
}
