//! The second step of the import: the join of the file with a stored track of the same kind,
//! and the question that the join needs.

use anyhow::{Context, Result};
use gpx::Gpx;
use jiff::{Timestamp, tz::TimeZone};

use super::{Prepared, days::Days};
use crate::{
    model::{Adventure, TrackKind},
    store::Store,
    tracks::{
        Point,
        file::{self, Span},
    },
};

/// What a track of the same kind in the adventure means for the import.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Join {
    /// The adventure has no track of the kind, so the file goes in as it is.
    Ready(Prepared),
    /// The track has the file already. The text says so, without "Nothing imported."
    Duplicate(String),
    /// A `y` to `question` imports `prepared`: the file that replaces the planned track, or the
    /// tracked track with the new segments.
    Ask {
        question: String,
        prepared: Prepared,
    },
}

/// The question that a track of the same kind needs, and the track after a `y`. The store gives
/// the stored file of a tracked track. The days of the question are in `zone`.
pub(crate) fn join(
    store: &Store,
    existing: Option<&Adventure>,
    kind: TrackKind,
    zone: &TimeZone,
    prepared: Prepared,
) -> Result<Join> {
    let Some((adventure, track)) =
        existing.and_then(|adventure| Some((adventure, adventure.track(kind)?)))
    else {
        return Ok(Join::Ready(prepared));
    };
    if kind == TrackKind::Planned {
        let question = format!("\"{}\" has a planned track. Replace it?", adventure.name);
        return Ok(Join::Ask { question, prepared });
    }
    let stored = store
        .track_file(adventure.id, kind)?
        .context("the tracked track has no GPX file")?;
    let stored = file::read(&stored)?;
    let known = Known::new(&stored, &track.file_names, &prepared.file_names);
    let spans = file::spans(&prepared.gpx);
    // `spans` and `segments` both follow the lines of the file, so they pair up.
    let segments = file::segments(&prepared.gpx);
    let (mut skipped, mut added): (Vec<&[Point]>, Vec<&[Point]>) = (Vec::new(), Vec::new());
    for (&span, segment) in spans.iter().zip(&segments) {
        let group = if known.has(span) {
            &mut skipped
        } else {
            &mut added
        };
        group.push(segment);
    }
    let file_name = &prepared.file_names[0];
    if added.is_empty() {
        return Ok(Join::Duplicate(format!(
            "\"{}\" has the segments of {file_name} already.",
            adventure.name
        )));
    }
    let days = Days::new(&skipped, &added, zone);
    let question = days.question(&adventure.name, file_name);
    let new_segments = file::retain_lines(prepared.gpx, |span| !known.has(span));
    let gpx = file::append(known.outgrown(stored, &spans), new_segments);
    let mut file_names = track.file_names.clone();
    for name in prepared.file_names {
        if !file_names.contains(&name) {
            file_names.push(name);
        }
    }
    let prepared = Prepared {
        bytes: file::write(&gpx)?,
        gpx,
        file_names,
        link: prepared.link,
        note: days.note(),
    };
    Ok(Join::Ask { question, prepared })
}

/// What the stored track has already: the span of each timed segment, and whether it has the
/// name of the added file. The import and the merge share it.
pub(crate) struct Known {
    spans: Vec<(Timestamp, Option<Timestamp>)>,
    file_name: bool,
}

impl Known {
    /// The stored file with its file names, against the file names of the added file.
    pub(crate) fn new(stored: &Gpx, stored_names: &[String], added_names: &[String]) -> Self {
        Self {
            spans: file::spans(stored)
                .into_iter()
                .filter_map(|(start, end)| Some((start?, end)))
                .collect(),
            file_name: added_names.iter().any(|name| stored_names.contains(name)),
        }
    }

    /// Whether the track has a segment of the file: a segment with the same first time that ends
    /// as late or later. A segment without a time is known when the track has the name of the
    /// file.
    pub(crate) fn has(&self, (start, end): Span) -> bool {
        start.map_or(self.file_name, |start| {
            self.spans
                .iter()
                .any(|&(stored, stored_end)| stored == start && stored_end >= end)
        })
    }

    /// Drops the stored segments that a longer segment of `added` with the same first time
    /// replaces, for example a recording that a sync saved before the end of the day.
    pub(crate) fn outgrown(&self, stored: Gpx, added: &[Span]) -> Gpx {
        let longer: Vec<Timestamp> = added
            .iter()
            .filter(|&&span| !self.has(span))
            .filter_map(|&(start, _)| start)
            .collect();
        file::retain_lines(stored, |(start, _)| {
            !start.is_some_and(|start| longer.contains(&start))
        })
    }
}
