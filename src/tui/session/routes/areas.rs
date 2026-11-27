//! The fetch of the protected areas along a track. The task asks the BfN and Overpass and finds
//! the sections, then sends `Msg::AreasFetched`. The store write happens in the loop. A track
//! without areas asks one time per run, when its adventure shows and its shape is there. `r`
//! asks again.

use std::time::Instant;

use super::Session;
use crate::{
    areas::{self, Fetched, Stamp},
    model::{AdventureId, TrackKind},
    msg::Msg,
    tui::routes::app::AREA_PAUSE,
};

impl Session {
    /// Starts the fetch of the track of the view of the selected adventure, if the track has
    /// no areas and did not ask in this run.
    pub(super) fn follow_areas(&mut self) {
        let Some(adventure) = self.app.selected() else {
            return;
        };
        let Some((kind, areas)) = self.app.shown_areas(adventure) else {
            return;
        };
        let id = adventure.id;
        if !areas.is_empty()
            || self.app.areas.loading.is_some()
            || self.app.areas.asked.contains(&(id, kind))
        {
            return;
        }
        self.start_areas(id, kind);
    }

    /// `r`: fetches the areas of the track again, after the pause since the last fetch.
    pub(super) fn fetch_areas(&mut self, id: AdventureId, kind: TrackKind) {
        if self.app.areas.loading.is_some() {
            "The protected areas load already.".clone_into(&mut self.app.status.text);
            return;
        }
        if self.app.areas.waits(Instant::now()) {
            self.app.status.text = format!(
                "The last fetch of the areas started less than {} s ago. r again later.",
                AREA_PAUSE.as_secs()
            );
            return;
        }
        if !self.start_areas(id, kind) {
            "The track loads. r again later.".clone_into(&mut self.app.status.text);
        } else if self.app.areas.loading.is_some() {
            "Fetching the protected areas…".clone_into(&mut self.app.status.text);
        }
    }

    /// Starts the task for the track of `kind` of `id`. `false` while its shape is not there.
    /// Without sites, the fetch is off and nothing starts.
    fn start_areas(&mut self, id: AdventureId, kind: TrackKind) -> bool {
        let Some(sites) = self.area_sites.clone() else {
            return true;
        };
        let Some(track) = self
            .app
            .adventure_by_id(id)
            .and_then(|adventure| adventure.track(kind))
        else {
            return false;
        };
        let Some(shape) = self.app.shapes.get(&id).and_then(|shapes| shapes.get(kind)) else {
            return false;
        };
        let stamp = Stamp::of(track);
        let bounds = (track.stats.south_west, track.stats.north_east);
        let lines = shape.lines.clone();
        self.app.areas.start((id, kind), Instant::now());
        let tx = self.tx.clone();
        tokio::spawn(async move {
            let result = areas::fetch(&sites, lines, bounds).await;
            if let Err(error) = &result {
                tracing::warn!(error, adventure = id.0, "fetch the protected areas");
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
        true
    }

    /// A fetch ended. The sections go into the store, and the adventures load again. A result
    /// for a track that changed meanwhile drops.
    pub(super) fn areas_fetched(
        &mut self,
        id: AdventureId,
        kind: TrackKind,
        stamp: &Stamp,
        result: Result<Fetched, String>,
    ) -> bool {
        let key = (id, kind);
        let current = self
            .app
            .adventure_by_id(id)
            .and_then(|adventure| adventure.track(kind))
            .map(Stamp::of);
        if current.as_ref() != Some(stamp) {
            self.app.areas.ended(key, None);
            self.follow_selection();
            return true;
        }
        let fetched = match result {
            Ok(fetched) => fetched,
            Err(error) => {
                self.app.status.error = Some(format!("The areas do not load: {error}"));
                self.app.areas.ended(key, Some(error));
                return true;
            }
        };
        let stored = self
            .store
            .replace_areas(id, kind, &fetched.sections)
            .and_then(|()| self.store.adventures());
        match stored {
            Ok(adventures) => {
                self.app.areas.ended(key, None);
                self.app.areas_stored(adventures);
                self.app.status.error.clone_from(&fetched.note);
                self.app.areas.noted(key, fetched.note);
            }
            Err(error) => {
                tracing::warn!(error = %error, "store the protected areas");
                self.app
                    .areas
                    .ended(key, Some(format!("The areas do not save: {error:#}")));
            }
        }
        self.follow_selection();
        true
    }
}
