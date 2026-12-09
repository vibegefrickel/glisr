//! `glisr route import`: a GPX file becomes the planned or the tracked track of an adventure.
//!
//! The import fills missing elevations from Open-Meteo, finds the adventure, asks `y` before it
//! appends or replaces a track, calculates the stats and asks Nominatim for the name of the start.
//! It writes it all in one transaction. The questions use `input` and `output`, so the tests
//! answer them. The Routes tab runs the same steps, `load`, `join` and `draft`, and asks the
//! question of `join` in its message row. Each step has its own file.

mod days;
mod draft;
mod join;
mod load;
mod loaded;

use std::{
    io::{BufRead, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

use anyhow::{Context, Result};
use gpx::Gpx;
use jiff::tz::TimeZone;

use self::load::file_name;
pub(crate) use self::{
    draft::{days, draft},
    join::{Join, Known, join},
    load::load,
    loaded::{Loaded, join_stored},
};
use super::{
    file, find_adventure, lines,
    matching::{planned_match, same_way},
    stored_lines, summary,
};
use crate::{
    model::{Adventure, AdventureId, AdventureTarget, TrackDraft, TrackKind},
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
    /// The offline file of the elevations (O2c) and the places (O2d). `None` reads no file.
    pub(crate) offline: Option<&'a crate::offline::Source>,
    /// The file asked Open-Meteo or Nominatim. Only then does the next file wait `pause`.
    pub(crate) asked_web: AtomicBool,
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
    // shortcut: the days use the zone of the Mac, not the zone of the trip. A recording abroad can
    // get the day before or after. Read the zone at the track start when trips leave Central Europe.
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

/// Imports `files` one after the other, with the pause after a file that asked the web. A file
/// that fails does not stop the next files, and the result names the number of the failed
/// files. One file gives its own error.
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
    for file in files {
        // The offline file needs no pause, only a web request does.
        if services.asked_web.swap(false, Ordering::Relaxed) {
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
    let target = target(store, &adventures, request, &prepared.gpx, input, output)?;
    // `join_stored` takes the stored track before it loads the adventure again, as `:import` does.
    let (join, existing, seen) = match &target {
        AdventureTarget::Existing(id) => {
            let loaded = join_stored(
                store,
                *id,
                request.kind,
                request.zone,
                prepared,
                String::new(),
            )?;
            (loaded.join, Some(loaded.adventure), loaded.seen)
        }
        AdventureTarget::New(_) => (
            join(store, None, request.kind, request.zone, prepared)?,
            None,
            None,
        ),
    };
    let existing = existing.as_ref();
    let Some(prepared) = answer(join, input, output)? else {
        writeln!(output, "Nothing imported.")?;
        return Ok(None);
    };
    let note = prepared.note.clone();
    let draft = draft(services, existing, request.kind, request.zone, prepared).await?;
    // Another glisr can change the track during the question. The save compares it in its
    // transaction and does not overwrite the rows.
    let id = match &target {
        AdventureTarget::Existing(id) => {
            store.save_seen_track((*id).into(), seen.as_ref(), &draft)?
        }
        AdventureTarget::New(_) => store.save_track(&target, &draft)?,
    };
    report(&target, id, &draft, note.as_deref(), output)?;
    Ok(Some(id))
}

/// The adventure of `--to`. Without it, a tracked track first looks for its planned adventure,
/// and else the track makes a new adventure.
fn target(
    store: &Store,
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
        && let Some(found) = suggestion(store, adventures, gpx, request.zone)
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

/// The planned adventure near the start and the first day of the recording, whose line overlaps
/// the recording. A planned file that does not read counts as another way.
fn suggestion<'a>(
    store: &Store,
    adventures: &'a [Adventure],
    gpx: &Gpx,
    zone: &TimeZone,
) -> Option<&'a Adventure> {
    let segments = file::segments(gpx);
    let start = segments.iter().flatten().next()?.coordinate;
    let (first, _) = *days(&segments, zone).first()?;
    let recording = lines(&segments);
    planned_match(adventures, start, first, |adventure| {
        match stored_lines(store, adventure.id, TrackKind::Planned) {
            Ok(planned) => planned.is_some_and(|planned| same_way(&recording, &planned)),
            Err(error) => {
                tracing::warn!(error = %error, adventure = adventure.id.0, "read a planned track");
                false
            }
        }
    })
}

/// A track of the same kind asks first. A second tracked file joins the first as more segments,
/// and a second planned file replaces the first. `None` when the user answers no.
fn answer(
    join: Join,
    input: &mut impl BufRead,
    output: &mut impl Write,
) -> Result<Option<Prepared>> {
    match join {
        Join::Ready(prepared) => Ok(Some(prepared)),
        Join::Duplicate(text) => {
            // The caller ends the line with "Nothing imported."
            write!(output, "{text} ")?;
            Ok(None)
        }
        Join::Ask { question, prepared } => Ok(ask(&question, input, output)?.then_some(prepared)),
    }
}

/// Asks a question that `y` answers. Every other answer is no. The merge and the split ask
/// with it too.
pub(crate) fn ask(
    question: &str,
    input: &mut impl BufRead,
    output: &mut impl Write,
) -> Result<bool> {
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
