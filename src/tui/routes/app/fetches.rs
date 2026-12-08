//! The fetches of the data along the tracks: the protected areas and the POIs. A track without
//! data asks the network one time per run, and `r` asks again. One fetch of each kind runs at a
//! time, and `r` waits `PAUSE` after the start of the last fetch, so Overpass gets no burst.

use std::{
    collections::HashSet,
    time::{Duration, Instant},
};

use crate::{
    model::{AdventureId, TrackKind},
    tui::routes::app::App,
};

/// The wait after the start of a fetch before `r` starts the next one.
pub(crate) const PAUSE: Duration = Duration::from_secs(30);

/// One track of one adventure.
pub(crate) type TrackKey = (AdventureId, TrackKind);

/// The fetches of one kind of data along the tracks in this run: the areas or the POIs.
#[derive(Debug, Default)]
pub(crate) struct Fetches {
    /// The tracks that asked the network in this run, or whose complete fetch the store marks. A
    /// track without complete data asks one time.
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
    /// The text that this kind put into the error of the status row. A later fetch of this
    /// kind clears only this text, never the error of the other kind.
    pub(crate) shown: Option<String>,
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

    /// The tracks of `id` changed or went away, so they ask the network again. Their error and
    /// their note go too, because SQLite can give the id to a new adventure.
    pub(crate) fn forget(&mut self, id: AdventureId) {
        self.asked.retain(|(adventure, _)| *adventure != id);
        let theirs = |key: &TrackKey| key.0 == id;
        if self.failed.as_ref().is_some_and(|(key, _)| theirs(key)) {
            self.failed = None;
        }
        if self.note.as_ref().is_some_and(|(key, _)| theirs(key)) {
            self.note = None;
        }
    }

    /// The fetch asked no web service, so `r` needs no pause after it.
    pub(crate) const fn offline_only(&mut self) {
        self.started = None;
    }

    /// `true` while `r` must wait at `now`.
    pub(crate) fn waits(&self, now: Instant) -> bool {
        self.started
            .is_some_and(|started| now.saturating_duration_since(started) < PAUSE)
    }

    /// Puts `text` into the error of the status row `status_error`.
    pub(crate) fn show(&mut self, status_error: &mut Option<String>, text: String) {
        self.shown = Some(text.clone());
        *status_error = Some(text);
    }

    /// Clears the error of the status row, if this kind put it there.
    pub(crate) fn clear(&mut self, status_error: &mut Option<String>) {
        if let Some(shown) = self.shown.take()
            && status_error.as_ref() == Some(&shown)
        {
            *status_error = None;
        }
    }

    /// The error of the last fetch of `key`, if it failed.
    pub(crate) fn error_of(&self, key: TrackKey) -> Option<&str> {
        self.failed
            .as_ref()
            .filter(|(failed, _)| *failed == key)
            .map(|(_, error)| error.as_str())
    }
}

impl App {
    /// `true` while the selected adventure shows the track of `key`, so the status row can
    /// show the error or the note of its fetch.
    pub(crate) fn shows(&self, (id, kind): TrackKey) -> bool {
        self.selected()
            .is_some_and(|adventure| adventure.id == id && adventure.top_track() == Some(kind))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fetch_without_a_web_request_ends_the_pause() {
        let mut fetches = Fetches::default();
        let now = Instant::now();
        fetches.start((AdventureId(1), TrackKind::Planned), now);
        assert!(fetches.waits(now));
        fetches.offline_only();
        assert!(!fetches.waits(now));
    }

    #[test]
    fn forget_drops_the_asks_the_error_and_the_note_of_the_adventure_only() {
        let (ridge, lake) = (
            (AdventureId(7), TrackKind::Planned),
            (AdventureId(8), TrackKind::Planned),
        );
        let mut fetches = Fetches::default();
        fetches.start(lake, Instant::now());
        fetches.ended(lake, None);
        fetches.noted(lake, Some("Overpass stopped early.".to_owned()));
        fetches.start(ridge, Instant::now());
        fetches.ended(ridge, Some("HTTP status 502".to_owned()));
        fetches.forget(AdventureId(8));
        assert_eq!(fetches.note_of(lake), None);
        assert!(!fetches.asked.contains(&lake));
        assert_eq!(fetches.error_of(ridge), Some("HTTP status 502"));
        // A new adventure with the reused id 7 shows no old error.
        fetches.forget(AdventureId(7));
        assert_eq!(fetches.error_of(ridge), None);
        assert!(fetches.asked.is_empty());
    }
}
