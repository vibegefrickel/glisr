//! The fetch of the POIs along a track. The task asks Overpass and places the POIs, then sends
//! `Msg::PoisFetched`. The store write happens in the loop. A track without POIs and without the
//! mark of a complete fetch asks one time per run, when its adventure shows and its shape is
//! there. `r` asks again for the areas and the POIs. The start of a fetch removes the stored POIs
//! of the track, so a failed fetch leaves none and shows its error.

use std::time::Instant;

use super::Session;
use crate::{
    areas::Stamp,
    model::{AdventureId, TrackKind},
    msg::Msg,
    pois::{self, Fetched},
    tui::{
        routes::app::{FETCH_PAUSE, TrackKey},
        session::task,
    },
};

/// What `r` did for one kind of data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Refetch {
    Started,
    /// A fetch of this kind runs already.
    Loading,
    /// The last fetch started less than `FETCH_PAUSE` ago.
    Waits,
    /// The shape of the track is not there yet.
    NoShape,
    /// The fetch is off: a test without the service.
    Off,
}

impl Refetch {
    /// The text of the status row for the data `noun`. `Off` has none.
    fn text(self, noun: &str) -> Option<String> {
        match self {
            Self::Started => Some(format!("Fetching the {noun}…")),
            Self::Loading => Some(format!("The {noun} load already.")),
            Self::Waits => Some(format!(
                "The last fetch of the {noun} started less than {} s ago. r again later.",
                FETCH_PAUSE.as_secs()
            )),
            Self::NoShape => Some("The track loads. r again later.".to_owned()),
            Self::Off => None,
        }
    }
}

/// The text of the status row after `r`.
fn refetch_text(areas: Refetch, pois: Refetch) -> String {
    if areas == Refetch::Started && pois == Refetch::Started {
        return "Fetching the protected areas and the POIs…".to_owned();
    }
    if areas == Refetch::NoShape || pois == Refetch::NoShape {
        return "The track loads. r again later.".to_owned();
    }
    [areas.text("protected areas"), pois.text("POIs")]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" ")
}

impl Session {
    /// `r`: fetches the areas and the POIs of the track again.
    pub(super) fn fetch_along(&mut self, id: AdventureId, kind: TrackKind) {
        // A failed read of the shape stays in the cache, so a held key does not read a broken
        // file again and again. Only `r` reads it again.
        if self
            .app
            .shapes
            .get(&id)
            .is_some_and(|shapes| shapes.error(kind).is_some())
        {
            self.app.drop_shapes(id);
            self.app.status.error = None;
            self.follow_selection();
            "The track loads again. r again later.".clone_into(&mut self.app.status.text);
            return;
        }
        let areas = self.fetch_areas(id, kind);
        let pois = self.fetch_pois(id, kind);
        self.app.status.text = refetch_text(areas, pois);
    }

    /// Starts the fetch of the track on top of the selected adventure, if the track has
    /// no POIs, no mark of a complete fetch, and did not ask in this run.
    pub(super) fn follow_pois(&mut self) {
        let Some(adventure) = self.app.selected() else {
            return;
        };
        let Some((kind, pois)) = self.app.shown_pois(adventure) else {
            return;
        };
        let id = adventure.id;
        if !pois.is_empty()
            || self.app.pois.loading.is_some()
            || self.app.pois.asked.contains(&(id, kind))
        {
            return;
        }
        // A complete fetch that found no POIs needs no new fetch at the next start.
        if self.store.pois_fetched(id, kind).unwrap_or_else(|error| {
            tracing::warn!(error = %error, "read the mark of the POI fetch");
            false
        }) {
            self.app.pois.asked.insert((id, kind));
            return;
        }
        self.start_pois(id, kind);
    }

    /// The POI part of `r`, after the pause since the last fetch.
    fn fetch_pois(&mut self, id: AdventureId, kind: TrackKind) -> Refetch {
        if self.poi_site.is_none() {
            return Refetch::Off;
        }
        if self.app.pois.loading.is_some() {
            return Refetch::Loading;
        }
        if self.app.pois.waits(Instant::now()) {
            return Refetch::Waits;
        }
        self.start_pois(id, kind)
    }

    /// Starts the task for the track of `kind` of `id`, if its shape is there. Without a site,
    /// the fetch is off and nothing starts.
    fn start_pois(&mut self, id: AdventureId, kind: TrackKind) -> Refetch {
        let Some(interpreter) = self.poi_site.clone() else {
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
        let config = self.pois_config.clone();
        self.app.pois.start((id, kind), Instant::now());
        self.clear_pois(id, kind);
        let tx = self.tx.clone();
        let offline = self.offline.clone();
        tokio::spawn(async move {
            let fetch =
                async move { pois::fetch(&interpreter, lines, &config, offline.as_ref()).await };
            let result = task::caught(fetch).await;
            if let Err(error) = &result {
                tracing::warn!(error, adventure = id.0, "fetch the POIs");
            }
            let message = Msg::PoisFetched {
                id,
                kind,
                stamp,
                result,
            };
            if tx.send(message).is_err() {
                tracing::debug!("the loop ended before the POIs arrived");
            }
        });
        Refetch::Started
    }

    /// Removes the stored POIs of the track before a fetch, so the map shows only what the
    /// fetch finds. A failed write keeps the old POIs and the fetch goes on.
    fn clear_pois(&mut self, id: AdventureId, kind: TrackKind) {
        match self
            .store
            .clear_pois(id, kind)
            .and_then(|()| self.store.adventures())
        {
            Ok(adventures) => self.app.reloaded(adventures),
            Err(error) => tracing::warn!(error = %error, "clear the POIs before the fetch"),
        }
    }

    /// A fetch ended. Its result goes into the app, then the selected adventure gets its own
    /// fetch, if it needs one.
    pub(super) fn pois_fetched(
        &mut self,
        id: AdventureId,
        kind: TrackKind,
        stamp: &Stamp,
        result: Result<Fetched, String>,
    ) -> bool {
        self.keep_pois((id, kind), stamp, result);
        self.follow_selection();
        true
    }

    /// Shows the note of a fetch in the status row while its track is in view, and keeps it.
    fn show_note(&mut self, key: TrackKey, shows: bool, note: Option<String>) {
        if let (true, Some(text)) = (shows, &note) {
            self.app.pois.show(&mut self.app.status.error, text.clone());
        }
        self.app.pois.noted(key, note);
    }

    /// The POIs go into the store, and the adventures load again. A result for a track that
    /// changed meanwhile drops. An error, or an answer that stopped early, stores no POIs. The
    /// status row shows the error or the note only while the track is in view.
    fn keep_pois(&mut self, key: TrackKey, stamp: &Stamp, result: Result<Fetched, String>) {
        let (id, kind) = key;
        let current = self
            .app
            .adventure_by_id(id)
            .and_then(|adventure| adventure.track(kind))
            .map(Stamp::of);
        // Also a result that drops tells whether the fetch asked Overpass.
        if result.as_ref().is_ok_and(|fetched| !fetched.web) {
            self.app.pois.offline_only();
        }
        if current.as_ref() != Some(stamp) {
            self.app.pois.ended(key, None);
            return;
        }
        let shows = self.app.shows(key);
        let fetched = match result {
            Ok(fetched) => fetched,
            Err(error) => {
                if shows {
                    let text = format!("The POIs do not load: {error}");
                    self.app.pois.show(&mut self.app.status.error, text);
                }
                self.app.pois.ended(key, Some(error));
                return;
            }
        };
        // A note means that the fetch is not complete: Overpass stopped early, or the offline
        // data does not cover the track. The POIs that came stay, without the mark.
        let note = fetched.note;
        let stored = if note.is_some() && fetched.pois.is_empty() {
            self.app.pois.ended(key, None);
            self.show_note(key, shows, note);
            return;
        } else if note.is_some() {
            self.store
                .replace_partial_pois(id, kind, stamp, &fetched.pois)
        } else {
            self.store.replace_pois(id, kind, stamp, &fetched.pois)
        }
        .and_then(|()| self.store.adventures());
        match stored {
            Ok(adventures) => {
                self.app.pois.ended(key, None);
                self.app.reloaded(adventures);
                self.app.pois.clear(&mut self.app.status.error);
                self.show_note(key, shows, note);
            }
            Err(error) => {
                tracing::warn!(error = %error, "store the POIs");
                self.app
                    .pois
                    .ended(key, Some(format!("The POIs do not save: {error:#}")));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_text_of_r_joins_the_two_kinds() {
        assert_eq!(
            refetch_text(Refetch::Started, Refetch::Started),
            "Fetching the protected areas and the POIs…"
        );
        assert_eq!(
            refetch_text(Refetch::Started, Refetch::NoShape),
            "The track loads. r again later."
        );
        assert_eq!(
            refetch_text(Refetch::Loading, Refetch::Waits),
            "The protected areas load already. The last fetch of the POIs started less than 30 s ago. r again later."
        );
        assert_eq!(
            refetch_text(Refetch::Off, Refetch::Started),
            "Fetching the POIs…"
        );
    }
}
