//! The fetches of the data along the tracks: the protected areas and the POIs. A track without
//! data asks the network one time per run, and `r` asks again. One fetch of each kind runs at a
//! time, and `r` waits `PAUSE` after the start of the last fetch, so Overpass gets no burst.

use std::{
    collections::HashSet,
    time::{Duration, Instant},
};

use crate::model::{AdventureId, TrackKind};

/// The wait after the start of a fetch before `r` starts the next one.
pub(crate) const PAUSE: Duration = Duration::from_secs(30);

/// One track of one adventure.
pub(crate) type TrackKey = (AdventureId, TrackKind);

/// The fetches of one kind of data along the tracks in this run: the areas or the POIs.
#[derive(Debug, Default)]
pub(crate) struct Fetches {
    /// The tracks that asked the network in this run. A track without data asks one time.
    pub(crate) asked: HashSet<TrackKey>,
    /// The track whose fetch runs now.
    pub(crate) loading: Option<TrackKey>,
    /// The start of the last fetch, for the pause of `r`.
    pub(crate) started: Option<Instant>,
    /// The last fetch that failed, and its error.
    pub(crate) failed: Option<(TrackKey, String)>,
    /// The note of the last fetch that kept a part of the data: a layer or a service that did
    /// not answer, or an answer that can miss a part.
    pub(crate) note: Option<(TrackKey, String)>,
}

impl Fetches {
    /// A fetch of `key` starts at `now`.
    pub(crate) fn start(&mut self, key: TrackKey, now: Instant) {
        self.asked.insert(key);
        self.loading = Some(key);
        self.started = Some(now);
    }

    /// The fetch of `key` ended. `error` is its error, if it failed.
    pub(crate) fn ended(&mut self, key: TrackKey, error: Option<String>) {
        if self.loading == Some(key) {
            self.loading = None;
        }
        match error {
            Some(error) => self.failed = Some((key, error)),
            None if self
                .failed
                .as_ref()
                .is_some_and(|(failed, _)| *failed == key) =>
            {
                self.failed = None;
            }
            None => {}
        }
    }

    /// The fetch of `key` stored its data with `note`, or without a note.
    pub(crate) fn noted(&mut self, key: TrackKey, note: Option<String>) {
        match note {
            Some(note) => self.note = Some((key, note)),
            None if self.note.as_ref().is_some_and(|(noted, _)| *noted == key) => {
                self.note = None;
            }
            None => {}
        }
    }

    /// The note of the last fetch of `key`, if it kept only a part of the data.
    pub(crate) fn note_of(&self, key: TrackKey) -> Option<&str> {
        self.note
            .as_ref()
            .filter(|(noted, _)| *noted == key)
            .map(|(_, note)| note.as_str())
    }

    /// The tracks of `id` changed, so they ask the network again.
    pub(crate) fn forget(&mut self, id: AdventureId) {
        self.asked.retain(|(adventure, _)| *adventure != id);
    }

    /// `true` while `r` must wait at `now`.
    pub(crate) fn waits(&self, now: Instant) -> bool {
        self.started
            .is_some_and(|started| now.saturating_duration_since(started) < PAUSE)
    }

    /// The error of the last fetch of `key`, if it failed.
    pub(crate) fn error_of(&self, key: TrackKey) -> Option<&str> {
        self.failed
            .as_ref()
            .filter(|(failed, _)| *failed == key)
            .map(|(_, error)| error.as_str())
    }
}
