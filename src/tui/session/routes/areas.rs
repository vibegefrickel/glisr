//! The fetch of the protected areas along a track. The task asks the BfN and Overpass and finds
//! the sections, then sends `Msg::AreasFetched`. The store write happens in the loop. A track
//! asks the sources without a mark one time per run, when its adventure shows and its shape is
//! there. `r` asks every source again.

use std::time::Instant;

use super::{Session, pois::Refetch};
use crate::{
    areas::{self, Fetched, Stamp},
    model::{AdventureId, AreaSource, TrackKind},
    msg::Msg,
    tui::{routes::app::TrackKey, session::task},
};

impl Session {
    /// Starts the fetch of the track on top of the selected adventure, if a source of the
    /// track has no mark and the track did not ask in this run. The marks load with the stored
    /// areas, so the check needs no store access.
    pub(super) fn follow_areas(&mut self) {
        if self.area_sites.is_none() || self.app.areas.loading.is_some() {
            return;
        }
        let Some(adventure) = self.app.selected() else {
            return;
        };
        let Some((kind, _)) = self.app.shown_areas(adventure) else {
            return;
        };
        let key = (adventure.id, kind);
        let Some(track) = adventure.track(kind) else {
            return;
        };
        let has_shape = self
            .app
            .shapes
            .get(&key.0)
            .is_some_and(|shapes| shapes.get(kind).is_some());
        if !has_shape
            || self.app.areas.asked.contains(&key)
            || track.area_marks.len() == AreaSource::ALL.len()
        {
            return;
        }
        let marked = track.area_marks.clone();
        self.start_areas(key.0, kind, marked);
    }

    /// `r`: fetches the areas of the track again, after the pause since the last fetch.
    pub(super) fn fetch_areas(&mut self, id: AdventureId, kind: TrackKind) -> Refetch {
        if self.area_sites.is_none() {
            return Refetch::Off;
        }
        if self.app.areas.loading.is_some() {
            return Refetch::Loading;
        }
        if self.app.areas.waits(Instant::now()) {
            return Refetch::Waits;
        }
        self.start_areas(id, kind, Vec::new())
    }

    /// Starts the task for the track of `kind` of `id`, if its shape is there. The task leaves
    /// out the sources of `marked`. Without sites, the fetch is off and nothing starts.
    fn start_areas(
        &mut self,
        id: AdventureId,
        kind: TrackKind,
        marked: Vec<AreaSource>,
    ) -> Refetch {
        let Some(sites) = self.area_sites.clone() else {
            return Refetch::Off;
        };
        let Some(track) = self
            .app
            .adventure_by_id(id)
            .and_then(|adventure| adventure.track(kind))
        else {
            return Refetch::NoShape;
        };
        let Some(shape) = self.app.shapes.get(&id).and_then(|shapes| shapes.get(kind)) else {
            return Refetch::NoShape;
        };
        let stamp = Stamp::of(track);
        let lines = shape.lines.clone();
        self.app.areas.start((id, kind), Instant::now());
        let tx = self.tx.clone();
        let offline = self.offline.clone();
        tokio::spawn(async move {
            let fetch = async move { areas::fetch(&sites, lines, marked, offline.as_ref()).await };
            let result = task::caught(fetch).await;
            match &result {
                Err(error) => tracing::warn!(error, adventure = id.0, "fetch the protected areas"),
                Ok(fetched) if fetched.failed() => {
                    let note = fetched.note().unwrap_or_default();
                    tracing::warn!(note, adventure = id.0, "the protected areas are partial");
                }
                Ok(_) => {}
            }
            let message = Msg::AreasFetched {
                id,
                kind,
                stamp,
                result,
            };
            if tx.send(message).is_err() {
                tracing::debug!("the loop ended before the areas arrived");
            }
        });
        Refetch::Started
    }

    /// A fetch ended. Its result goes into the app, then the selected adventure gets its own
    /// fetch, if it needs one.
    pub(super) fn areas_fetched(
        &mut self,
        id: AdventureId,
        kind: TrackKind,
        stamp: &Stamp,
        result: Result<Fetched, String>,
    ) -> bool {
        self.keep_areas((id, kind), stamp, result);
        self.follow_selection();
        true
    }

    /// The complete sources of a result go into the store, and the adventures load again. A
    /// result for a track that changed meanwhile drops. An error keeps the stored areas, and a
    /// failed source keeps its stored sections. The status row shows the error or the note only
    /// while the track is in view.
    fn keep_areas(&mut self, key: TrackKey, stamp: &Stamp, result: Result<Fetched, String>) {
        let (id, kind) = key;
        // Also a result that drops tells whether the fetch asked a web service.
        if result.as_ref().is_ok_and(|fetched| !fetched.web) {
            self.app.areas.offline_only();
        }
        let track = self
            .app
            .adventure_by_id(id)
            .and_then(|adventure| adventure.track(kind));
        if track.map(Stamp::of).as_ref() != Some(stamp) {
            self.app.areas.ended(key, None);
            return;
        }
        let stored = track.map_or_else(Vec::new, |track| track.areas.clone());
        let shows = self.app.shows(key);
        let fetched = match result {
            Ok(fetched) => fetched,
            Err(error) => {
                if shows {
                    let text = format!("The areas do not load: {error}");
                    self.app.areas.show(&mut self.app.status.error, text);
                }
                self.app.areas.ended(key, Some(error));
                return;
            }
        };
        let writes = fetched.writes(&stored);
        if !writes.is_empty() {
            let saved = self
                .store
                .replace_areas(id, kind, stamp, &writes)
                .and_then(|()| self.store.adventures());
            match saved {
                Ok(adventures) => self.app.reloaded(adventures),
                Err(error) => {
                    tracing::warn!(error = %error, "store the protected areas");
                    self.app
                        .areas
                        .ended(key, Some(format!("The areas do not save: {error:#}")));
                    return;
                }
            }
        }
        self.app.areas.ended(key, None);
        let note = fetched.note();
        match &note {
            Some(note) if shows => {
                self.app
                    .areas
                    .show(&mut self.app.status.error, note.clone());
            }
            _ => self.app.areas.clear(&mut self.app.status.error),
        }
        self.app.areas.noted(key, note);
    }
}
