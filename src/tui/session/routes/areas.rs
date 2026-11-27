//! The fetch of the protected areas along a track. The task asks the BfN and Overpass and finds
//! the sections, then sends `Msg::AreasFetched`. The store write happens in the loop. A track
//! without areas asks one time per run, when its adventure shows and its shape is there. `r`
//! asks again.

use std::time::Instant;

use super::{Session, pois::Refetch};
use crate::{
    areas::{self, Fetched, Stamp},
    model::{AdventureId, TrackKind},
    msg::Msg,
    tui::routes::app::TrackKey,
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
        self.start_areas(id, kind)
    }

    /// Starts the task for the track of `kind` of `id`, if its shape is there. Without sites,
    /// the fetch is off and nothing starts.
    fn start_areas(&mut self, id: AdventureId, kind: TrackKind) -> Refetch {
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

    /// The sections of a complete result go into the store, and the adventures load again. A
    /// result for a track that changed meanwhile drops. An error or a partial result keeps the
    /// stored areas. The status row shows the error or the note only while the track is in view.
    fn keep_areas(&mut self, key: TrackKey, stamp: &Stamp, result: Result<Fetched, String>) {
        let (id, kind) = key;
        let current = self
            .app
            .adventure_by_id(id)
            .and_then(|adventure| adventure.track(kind))
            .map(Stamp::of);
        if current.as_ref() != Some(stamp) {
            self.app.areas.ended(key, None);
            return;
        }
        let shows = self.app.shows(key);
        let (sections, note) = match result {
            Ok(Fetched::Complete { sections, note }) => (sections, note),
            Ok(Fetched::Partial(note)) => {
                self.app.areas.ended(key, None);
                if shows {
                    self.app
                        .areas
                        .show(&mut self.app.status.error, note.clone());
                }
                self.app.areas.noted(key, Some(note));
                return;
            }
            Err(error) => {
                if shows {
                    let text = format!("The areas do not load: {error}");
                    self.app.areas.show(&mut self.app.status.error, text);
                }
                self.app.areas.ended(key, Some(error));
                return;
            }
        };
        let stored = self
            .store
            .replace_areas(id, kind, &sections)
            .and_then(|()| self.store.adventures());
        match stored {
            Ok(adventures) => {
                self.app.areas.ended(key, None);
                self.app.areas_stored(adventures);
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
            Err(error) => {
                tracing::warn!(error = %error, "store the protected areas");
                self.app
                    .areas
                    .ended(key, Some(format!("The areas do not save: {error:#}")));
            }
        }
    }
}
