//! The protected areas of the selected adventure. The areas come from the store. A track
//! without areas asks the network one time per run, and `r` asks again. One fetch runs at a
//! time, and `r` waits `PAUSE` after the start of the last fetch, so Overpass gets no burst.
//! `ga` shows or hides the areas on the map.

use std::{
    collections::HashSet,
    time::{Duration, Instant},
};

use crate::{
    model::{Adventure, AdventureId, AreaSection, TrackKind},
    tui::routes::app::{App, Command},
};

/// The wait after the start of a fetch before `r` starts the next one.
pub(crate) const PAUSE: Duration = Duration::from_secs(30);

/// One track of one adventure.
pub(crate) type TrackKey = (AdventureId, TrackKind);

/// The fetches of this run and the switch of the map.
#[derive(Debug)]
pub(crate) struct AreaState {
    /// `ga`: the areas show on the map. On at the start.
    pub(crate) overlay: bool,
    /// The tracks that asked the network in this run. A track without areas asks one time.
    pub(crate) asked: HashSet<TrackKey>,
    /// The track whose fetch runs now.
    pub(crate) loading: Option<TrackKey>,
    /// The start of the last fetch, for the pause of `r`.
    pub(crate) started: Option<Instant>,
    /// The last fetch that failed, and its error.
    pub(crate) failed: Option<(TrackKey, String)>,
    /// The note of the last fetch that kept a part of the areas: a layer or a service that did
    /// not answer, or a layer that can miss areas.
    pub(crate) note: Option<(TrackKey, String)>,
}

impl Default for AreaState {
    fn default() -> Self {
        Self {
            overlay: true,
            asked: HashSet::new(),
            loading: None,
            started: None,
            failed: None,
            note: None,
        }
    }
}

impl AreaState {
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

    /// The fetch of `key` stored its areas with `note`, or without a note.
    pub(crate) fn noted(&mut self, key: TrackKey, note: Option<String>) {
        match note {
            Some(note) => self.note = Some((key, note)),
            None if self.note.as_ref().is_some_and(|(noted, _)| *noted == key) => {
                self.note = None;
            }
            None => {}
        }
    }

    /// The note of the last fetch of `key`, if it kept only a part of the areas.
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

impl App {
    /// `ga`: shows or hides the areas on the map.
    pub(crate) fn toggle_areas(&mut self) {
        self.areas.overlay = !self.areas.overlay;
        let text = if self.areas.overlay {
            "protected areas: shown on the map"
        } else {
            "protected areas: hidden on the map"
        };
        text.clone_into(&mut self.status.text);
    }

    /// `r`: asks the session to fetch the areas of the track of the view.
    pub(crate) fn fetch_areas_key(&mut self) -> Option<Command> {
        let adventure = self.selected()?;
        let Some(kind) = self.top_track(adventure) else {
            self.status.error = Some(format!(
                "No {} track, so no areas. Tab shows the other track.",
                self.view.name()
            ));
            return None;
        };
        Some(Command::FetchAreas {
            id: adventure.id,
            kind,
        })
    }

    /// The areas of the track of the view, and its kind.
    pub(crate) fn shown_areas<'a>(
        &self,
        adventure: &'a Adventure,
    ) -> Option<(TrackKind, &'a [AreaSection])> {
        let kind = self.top_track(adventure)?;
        Some((kind, adventure.track(kind)?.areas.as_slice()))
    }

    /// The store keeps the new areas, and `adventures` is the new state. The selection, the
    /// cursor and the scroll of the details stay.
    pub(crate) fn areas_stored(&mut self, adventures: Vec<Adventure>) {
        let selected = self.selected().map(|adventure| adventure.id);
        let (detail_cursor, detail_scroll) = (self.detail_cursor, self.detail_scroll);
        self.adventures = adventures;
        self.refresh_order();
        if let Some(id) = selected
            && self.show(id)
        {
            self.detail_cursor = detail_cursor;
            self.detail_scroll = detail_scroll;
        }
    }
}
