//! `glisr route import`: a GPX file becomes the planned or the tracked track of an adventure.
//!
//! The import fills missing elevations from Open-Meteo, finds the adventure, asks `y` before it
//! appends or replaces a track, calculates the stats and asks Nominatim for the name of the start.
//! It writes it all in one transaction. The questions use `input` and `output`, so the tests
//! answer them. The Routes tab runs the same steps, `load`, `join` and `draft`, and asks the
//! question of `join` in its message row.

mod days;
mod loaded;

use std::{
    io::{BufRead, Write},
    path::{Path, PathBuf},
    time::Duration,
};

use anyhow::{Context, Result};
use gpx::Gpx;
use jiff::{Timestamp, civil::Date, tz::TimeZone};

use self::days::Days;
pub(crate) use self::loaded::{Loaded, Seen, join_stored};
use super::{Point, elevation, file, find_adventure, matching::planned_match, stats, summary};
use crate::{
    geo::reverse,
    model::{Adventure, AdventureId, AdventureTarget, Coordinate, Track, TrackDraft, TrackKind},
    store::Store,
};

/// The pause between two files. Nominatim allows one request a second, and each new adventure
/// asks it one time.
pub(crate) const PAUSE: Duration = Duration::from_millis(1100);

/// The client and the base URLs of the web services. A test points them at its server.
pub(crate) struct Services<'a> {
    pub(crate) client: &'a reqwest::Client,
    pub(crate) elevation: &'a str,
    pub(crate) reverse: &'a str,
    /// The pause between two files. A test waits for nothing.
    pub(crate) pause: Duration,
}

/// What the user asked for on the command line.
#[derive(Clone, Copy)]
pub(crate) struct Request<'a> {
    pub(crate) file: &'a Path,
    pub(crate) kind: TrackKind,
    /// The name or the id of the adventure.
    pub(crate) to: Option<&'a str>,
    /// The name of a new adventure.
    pub(crate) name: Option<&'a str>,
    /// The zone of the days of a tracked track. The command uses the zone of the system.
    pub(crate) zone: &'a TimeZone,
}

/// The track as it goes into the store, before the stats.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Prepared {
    gpx: Gpx,
    /// The bytes that the store keeps: the file as it came, or the file after a change.
    bytes: Vec<u8>,
    file_names: Vec<String>,
    /// The Outdooractive page of the imported file, not of a stored file that it joins.
    link: Option<String>,
    /// The days that a second tracked file skips and adds, for the text after the save.
    note: Option<String>,
}

impl Prepared {
    /// The days that the import skips and adds, for the text after the save.
    pub(crate) fn note(&self) -> Option<&str> {
        self.note.as_deref()
    }
}

/// Imports `files` one after the other, with the pause between two files. A file that fails
/// does not stop the next files, and the result names the number of the failed files. One file
/// gives its own error.
pub(crate) async fn import_files(
    services: &Services<'_>,
    store: &Store,
    files: &[PathBuf],
    request: &Request<'_>,
    input: &mut impl BufRead,
    output: &mut impl Write,
) -> Result<()> {
    if let [file] = files {
        let request = Request { file, ..*request };
        return import(services, store, &request, input, output)
            .await
            .map(|_| ());
    }
    anyhow::ensure!(request.name.is_none(), "--name works with one file only");
    let mut failed = 0;
    for (index, file) in files.iter().enumerate() {
        if index > 0 {
            tokio::time::sleep(services.pause).await;
        }
        let request = Request { file, ..*request };
        if let Err(error) = import(services, store, &request, input, output).await {
            writeln!(output, "{}: {error:#}", file.display())?;
            failed += 1;
        }
    }
    anyhow::ensure!(
        failed == 0,
        "{failed} of {} files did not import",
        files.len()
    );
    Ok(())
}

/// Imports the file and returns the id of the adventure. `None` when the user answered no and
/// nothing changed.
pub(crate) async fn import(
    services: &Services<'_>,
    store: &Store,
    request: &Request<'_>,
    input: &mut impl BufRead,
    output: &mut impl Write,
) -> Result<Option<AdventureId>> {
    let prepared = load(services, request.file, output).await?;
    let adventures = store.adventures()?;
    let target = target(&adventures, request, &prepared.gpx, input, output)?;
    let existing = match &target {
        AdventureTarget::Existing(id) => adventures.iter().find(|adventure| adventure.id == *id),
        AdventureTarget::New(_) => None,
    };
    let Some(prepared) = join_track(store, existing, request, prepared, input, output)? else {
        writeln!(output, "Nothing imported.")?;
        return Ok(None);
    };
    let note = prepared.note.clone();
    let draft = draft(services, existing, request.kind, request.zone, prepared).await?;
    let id = store.save_track(&target, &draft)?;
    report(&target, id, &draft, note.as_deref(), output)?;
    Ok(Some(id))
}

/// Reads the file and fills its missing elevations. The notes of the fill go to `output`. The
/// Routes tab runs this step in a task, because it asks Open-Meteo.
pub(crate) async fn load(
    services: &Services<'_>,
    file: &Path,
    output: &mut impl Write,
) -> Result<Prepared> {
    let path = file.display();
    let bytes = std::fs::read(file).with_context(|| format!("cannot read {path}"))?;
    let mut gpx = file::read(&bytes).with_context(|| format!("cannot import {path}"))?;
    let bytes = fill_elevations(services, &mut gpx, bytes, output).await?;
    Ok(Prepared {
        link: file::outdooractive_link(&gpx),
        gpx,
        bytes,
        file_names: vec![file_name(file)],
        note: None,
    })
}

/// The name of the file without its folder, for the list of imported files.
fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// Asks Open-Meteo for the points without an elevation. If the request fails, the import goes on
/// without them, and the stats count no climb for these points.
async fn fill_elevations(
    services: &Services<'_>,
    gpx: &mut Gpx,
    bytes: Vec<u8>,
    output: &mut impl Write,
) -> Result<Vec<u8>> {
    let missing = file::missing_elevations(gpx);
    if missing.is_empty() {
        return Ok(bytes);
    }
    match elevation::elevations(services.client, services.elevation, &missing).await {
        Ok(values) => {
            file::fill_elevations(gpx, &values);
            tracing::info!(points = values.len(), "filled the missing elevations");
            writeln!(
                output,
                "Open-Meteo gave {} missing elevations.",
                values.len()
            )?;
            file::write(gpx)
        }
        Err(error) => {
            tracing::warn!(error = format!("{error:#}"), "fill the missing elevations");
            writeln!(
                output,
                "{} points have no elevation, and Open-Meteo did not answer: {error:#}",
                missing.len()
            )?;
            Ok(bytes)
        }
    }
}

/// The adventure of `--to`. Without it, a tracked track first looks for its planned adventure,
/// and else the track makes a new adventure.
fn target(
    adventures: &[Adventure],
    request: &Request<'_>,
    gpx: &Gpx,
    input: &mut impl BufRead,
    output: &mut impl Write,
) -> Result<AdventureTarget> {
    if let Some(query) = request.to {
        return Ok(AdventureTarget::Existing(
            find_adventure(adventures, query)?.id,
        ));
    }
    if request.kind == TrackKind::Tracked
        && let Some(found) = suggestion(adventures, gpx, request.zone)
    {
        let date = found
            .start_date
            .map_or_else(String::new, |date| format!(" of {date}"));
        let question = format!(
            "Add the track to the planned adventure \"{}\"{date}?",
            found.name
        );
        if ask(&question, input, output)? {
            return Ok(AdventureTarget::Existing(found.id));
        }
    }
    let name = request
        .name
        .map(str::to_owned)
        .or_else(|| file::name(gpx))
        .unwrap_or_else(|| stem(request.file));
    Ok(AdventureTarget::New(name))
}

/// The file name without its extension.
fn stem(path: &Path) -> String {
    path.file_stem().map_or_else(
        || file_name(path),
        |stem| stem.to_string_lossy().into_owned(),
    )
}

/// The planned adventure near the start and the first day of the recording.
fn suggestion<'a>(
    adventures: &'a [Adventure],
    gpx: &Gpx,
    zone: &TimeZone,
) -> Option<&'a Adventure> {
    let segments = file::segments(gpx);
    let start = segments.iter().flatten().next()?.coordinate;
    let (first, _) = days(&segments, zone)?;
    planned_match(adventures, start, first)
}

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

/// A track of the same kind asks first. A second tracked file joins the first as more segments,
/// and a second planned file replaces the first. `None` when the user answers no.
fn join_track(
    store: &Store,
    existing: Option<&Adventure>,
    request: &Request<'_>,
    prepared: Prepared,
    input: &mut impl BufRead,
    output: &mut impl Write,
) -> Result<Option<Prepared>> {
    match join(store, existing, request.kind, request.zone, prepared)? {
        Join::Ready(prepared) => Ok(Some(prepared)),
        Join::Duplicate(text) => {
            // The caller ends the line with "Nothing imported."
            write!(output, "{text} ")?;
            Ok(None)
        }
        Join::Ask { question, prepared } => Ok(ask(&question, input, output)?.then_some(prepared)),
    }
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
    let known = Known::new(track, &stored, &prepared);
    let (skipped, added): (Vec<_>, Vec<_>) = file::starts(&prepared.gpx)
        .into_iter()
        .partition(|start| known.has(*start));
    let file_name = &prepared.file_names[0];
    if added.is_empty() {
        return Ok(Join::Duplicate(format!(
            "\"{}\" has the segments of {file_name} already.",
            adventure.name
        )));
    }
    let days = Days::new(&skipped, &added, zone);
    let question = days.question(&adventure.name, file_name);
    let new_segments = file::retain_lines(prepared.gpx, |start| !known.has(start));
    let gpx = file::append(stored, new_segments);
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

/// What the stored track has already: the first times of its segments, and whether it has the
/// name of the file.
struct Known {
    starts: Vec<Timestamp>,
    file_name: bool,
}

impl Known {
    fn new(track: &Track, stored: &Gpx, prepared: &Prepared) -> Self {
        Self {
            starts: file::starts(stored).into_iter().flatten().collect(),
            file_name: prepared
                .file_names
                .iter()
                .any(|name| track.file_names.contains(name)),
        }
    }

    /// Whether the track has a segment of the file: a segment with the same first time. A
    /// segment without a time is known when the track has the name of the file.
    fn has(&self, start: Option<Timestamp>) -> bool {
        start.map_or(self.file_name, |start| self.starts.contains(&start))
    }
}

/// The stats, the days and the region of the track. The days of a tracked track are in `zone`.
pub(crate) async fn draft(
    services: &Services<'_>,
    existing: Option<&Adventure>,
    kind: TrackKind,
    zone: &TimeZone,
    prepared: Prepared,
) -> Result<TrackDraft> {
    let segments = file::segments(&prepared.gpx);
    let timed = kind == TrackKind::Tracked;
    let stats = stats::of_segments(&segments, timed).context("the track has no points")?;
    let needs_region = existing.is_none_or(|adventure| adventure.region.is_none());
    let region = if needs_region {
        region(services, stats.start).await
    } else {
        None
    };
    Ok(TrackDraft {
        kind,
        source: file::source(&prepared.gpx),
        file_names: prepared.file_names,
        gpx: prepared.bytes,
        stats,
        days: timed.then(|| days(&segments, zone)).flatten(),
        region,
        link: prepared.link,
    })
}

/// The first and the last day of the points with a time, in `zone`.
fn days(segments: &[Vec<Point>], zone: &TimeZone) -> Option<(Date, Date)> {
    let mut times = segments.iter().flatten().filter_map(|point| point.time);
    let first = times.next()?;
    let (earliest, latest) = times.fold((first, first), |(earliest, latest), time| {
        (earliest.min(time), latest.max(time))
    });
    let day = |time: Timestamp| time.to_zoned_datetime(zone.clone()).date();
    Some((day(earliest), day(latest)))
}

/// The closest name of the start from Nominatim. Without an answer, the adventure has no region,
/// and the log says why.
async fn region(services: &Services<'_>, start: Coordinate) -> Option<String> {
    match reverse::reverse(
        services.client,
        services.reverse,
        start.latitude,
        start.longitude,
    )
    .await
    {
        Ok(closest) => Some(closest.name),
        Err(error) => {
            tracing::warn!(error = format!("{error:#}"), "find the name of the start");
            None
        }
    }
}

/// Asks a question that `y` answers. Every other answer is no.
fn ask(question: &str, input: &mut impl BufRead, output: &mut impl Write) -> Result<bool> {
    write!(output, "{question} [y/N] ")?;
    output.flush()?;
    let mut line = String::new();
    input.read_line(&mut line).context("read the answer")?;
    Ok(line.trim().eq_ignore_ascii_case("y"))
}

/// The report on stdout: the adventure, the stats and the days that a second tracked file
/// skipped and added.
fn report(
    target: &AdventureTarget,
    id: AdventureId,
    draft: &TrackDraft,
    note: Option<&str>,
    output: &mut impl Write,
) -> Result<()> {
    let adventure = match target {
        AdventureTarget::New(name) => format!("the new adventure {} \"{name}\"", id.0),
        AdventureTarget::Existing(_) => format!("the adventure {}", id.0),
    };
    let region = draft
        .region
        .as_ref()
        .map_or_else(String::new, |region| format!(", start near {region}"));
    writeln!(
        output,
        "Imported the {} track into {adventure}{region}.",
        draft.kind.key()
    )?;
    writeln!(output, "  {}", summary(&draft.stats))?;
    if let Some(note) = note {
        writeln!(output, "  {note}")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
