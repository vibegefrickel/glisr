//! The pure part of a split: the name, the status and the dates of the new adventure, the status
//! of the old one, and the Outdooractive page that moves. The page moves when the `<link>` of the
//! moved file is the page, or when the id in the name of the moved file is in the page URL.

use std::path::Path;

use anyhow::{Result, bail};

use crate::model::{Adventure, AdventureSplit, DateRange, Status, TrackKind};

/// The reason why no track can move out of `adventure`. `None` when it has both tracks.
pub(crate) fn refusal(adventure: &Adventure) -> Option<String> {
    let both = [TrackKind::Planned, TrackKind::Tracked]
        .into_iter()
        .all(|kind| adventure.track(kind).is_some());
    (!both).then(|| {
        format!(
            "\"{}\" has one track. A split needs a planned and a tracked track.",
            adventure.name
        )
    })
}

/// What the GPX file of the moved track gives the split.
#[derive(Debug, Default)]
pub(crate) struct Moved {
    /// The date ranges of a tracked track, one per segment, joined.
    pub(crate) days: Vec<DateRange>,
    /// The hash of the GPX file, so the store refuses a split of a track that changed.
    pub(crate) file_hash: u64,
    /// The page of the tour on outdooractive.com from the `<link>` of the file. The import sets
    /// the page of the adventure from it.
    pub(crate) link: Option<String>,
}

/// The least digits of the id of Outdooractive in a file name `t348752632_name.gpx`, so a date
/// or a short number at the start of a file name is no id.
const LEAST_ID_DIGITS: usize = 6;

/// The split of the track of `kind` out of `adventure`.
/// A planned track makes a planned adventure without dates. A tracked track makes a `done`
/// adventure with its days, and the old adventure is `planned` again.
pub(crate) fn plan(
    adventure: &Adventure,
    kind: TrackKind,
    moved: &Moved,
) -> Result<AdventureSplit> {
    if let Some(reason) = refusal(adventure) {
        bail!(reason);
    }
    let file_names = adventure
        .track(kind)
        .map_or(&[][..], |track| track.file_names.as_slice());
    let (status, ranges, remaining_status) = match kind {
        TrackKind::Planned => (Status::Planned, Vec::new(), adventure.status),
        TrackKind::Tracked => (Status::Done, moved.days.clone(), Status::Planned),
    };
    Ok(AdventureSplit {
        from: adventure.id,
        kind,
        name: name(adventure, kind),
        status,
        ranges,
        file_hash: moved.file_hash,
        remaining_status,
        moves_page: adventure
            .outdooractive_url
            .as_deref()
            .is_some_and(|url| moved.link.as_deref() == Some(url) || names_page(url, file_names)),
        seen_status: adventure.status,
        seen_page: adventure.outdooractive_url.clone(),
    })
}

/// The name of the new adventure: the name of the first file of the track, without the folder,
/// the extension and the id of Outdooractive (`t123456789_`). Without a usable file name, the
/// name of the adventure with the kind.
pub(crate) fn name(adventure: &Adventure, kind: TrackKind) -> String {
    adventure
        .track(kind)
        .and_then(|track| track.file_names.first())
        .and_then(|file| file_name(file))
        .unwrap_or_else(|| format!("{} {}", adventure.name, kind.key()))
}

/// The stem of `file` without the id prefix. `None` when nothing is left.
fn file_name(file: &str) -> Option<String> {
    let stem = stem(file)?;
    let name = id_prefix(stem).map_or(stem, |(_, rest)| rest).trim();
    (!name.is_empty()).then(|| name.to_owned())
}

/// The file name without the folder and the extension.
fn stem(file: &str) -> Option<&str> {
    Path::new(file).file_stem()?.to_str()
}

/// The id of Outdooractive at the start of a file name `t123456789_name`, and the rest.
fn id_prefix(stem: &str) -> Option<(&str, &str)> {
    let rest = stem.strip_prefix('t')?;
    let end = rest.find(|character: char| !character.is_ascii_digit())?;
    let (id, rest) = rest.split_at(end);
    let rest = rest.strip_prefix('_')?;
    (id.len() >= LEAST_ID_DIGITS).then_some((id, rest))
}

/// `true` when the page `url` has the id of one of the files as a run of digits.
fn names_page(url: &str, file_names: &[String]) -> bool {
    file_names
        .iter()
        .filter_map(|file| id_prefix(stem(file)?))
        .any(|(id, _)| {
            url.split(|character: char| !character.is_ascii_digit())
                .any(|digits| digits == id)
        })
}
