//! `glisr route list`: the adventures in the order of the Routes tab, with their activity and the
//! stats of their tracks.

use std::{cmp::Reverse, io::Write};

use anyhow::Result;

use super::summary;
use crate::{
    model::{Adventure, Status},
    store::Store,
};

/// Writes the lines of the adventures to `output`.
pub(crate) fn list(store: &Store, output: &mut impl Write) -> Result<()> {
    let adventures = store.adventures()?;
    if adventures.is_empty() {
        writeln!(
            output,
            "No adventures yet. `glisr route import <file.gpx> --planned` adds one."
        )?;
    }
    for adventure in ordered(&adventures) {
        for line in lines(adventure) {
            writeln!(output, "{line}")?;
        }
    }
    Ok(())
}

/// The planned adventures first, the earliest first and the ones without a date last. Then the
/// done adventures, the latest first.
fn ordered(adventures: &[Adventure]) -> Vec<&Adventure> {
    let (mut planned, mut done): (Vec<&Adventure>, Vec<&Adventure>) = adventures
        .iter()
        .partition(|adventure| adventure.status == Status::Planned);
    planned.sort_by_key(|adventure| (adventure.start_date.is_none(), adventure.start_date));
    done.sort_by_key(|adventure| Reverse(adventure.start_date));
    planned.into_iter().chain(done).collect()
}

/// The head line of the adventure with its activity, then one line per track.
fn lines(adventure: &Adventure) -> Vec<String> {
    let ranges = adventure.ranges();
    let dates = if ranges.is_empty() {
        "no date".to_owned()
    } else {
        ranges
            .iter()
            .map(|&(start, end)| {
                if start == end {
                    start.to_string()
                } else {
                    format!("{start} – {end}")
                }
            })
            .collect::<Vec<_>>()
            .join(", ")
    };
    let region = adventure
        .region
        .as_ref()
        .map_or_else(String::new, |region| format!(" · {region}"));
    let mut lines = vec![format!(
        "{:>3}  {:<7}  {:<8}  {dates}  {}{region}",
        adventure.id.0,
        adventure.status.key(),
        adventure.activity.key(),
        adventure.name
    )];
    lines.extend(
        adventure
            .tracks
            .iter()
            .map(|track| format!("     {:<7}  {}", track.kind.key(), summary(&track.stats))),
    );
    lines
}
