//! `glisr route merge`: the merge of two adventures. The tracks move or join, the links, the
//! notes and the dates combine, and the adventure `from` goes away. The command and the key `M`
//! of the Routes tab both call `merge`.

mod plan;

use std::io::{BufRead, Write};

use anyhow::{Context, Result, ensure};
use jiff::{civil::Date, tz::TimeZone};

use super::{Point, file, find_adventure, stats, summary};
use crate::{
    model::{Adventure, AdventureId, KeepPlanned, TrackDraft, TrackKind},
    store::Store,
};

/// Both adventures have a planned track, so the user picks the one that stays.
pub(crate) fn both_planned(from: &Adventure, into: &Adventure) -> bool {
    from.track(TrackKind::Planned).is_some() && into.track(TrackKind::Planned).is_some()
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
    let question = format!(
        "Merge \"{}\" into \"{}\"? \"{}\" goes away.",
        from.name, into.name, from.name
    );
    if !ask(&question, input, output)? {
        writeln!(output, "Nothing merged.")?;
        return Ok(());
    }
    let mut keep = KeepPlanned::Into;
    if both_planned(from, into) {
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

/// The tracked track with the segments of both, `into` first. The stats cover all segments, and
/// the source of `into` stays.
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
    let kept = stored(into)?;
    let source = file::source(&kept);
    let gpx = file::append(kept, stored(from)?);
    let segments = file::segments(&gpx);
    let stats = stats::of_segments(&segments, true).context("the joined track has no points")?;
    let file_names = [into, from]
        .iter()
        .filter_map(|adventure| adventure.track(TrackKind::Tracked))
        .flat_map(|track| track.file_names.iter().cloned())
        .collect();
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

/// The first and the last day of the points with a time, in `zone`.
fn days(segments: &[Vec<Point>], zone: &TimeZone) -> Option<(Date, Date)> {
    let times = segments.iter().flatten().filter_map(|point| point.time);
    let earliest = times.clone().min()?;
    let latest = times.max()?;
    let day = |time: jiff::Timestamp| time.to_zoned_datetime(zone.clone()).date();
    Some((day(earliest), day(latest)))
}

/// Asks a question that `y` answers. Every other answer is no.
fn ask(question: &str, input: &mut impl BufRead, output: &mut impl Write) -> Result<bool> {
    write!(output, "{question} [y/N] ")?;
    output.flush()?;
    let mut line = String::new();
    input.read_line(&mut line).context("read the answer")?;
    Ok(line.trim().eq_ignore_ascii_case("y"))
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
