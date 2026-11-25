//! The commands of the app state: the quit, the browser, the store and the network tasks of the
//! place edits.

use crate::{
    meteo::cache,
    model::{Place, PlaceId},
    tui::{session::weather::Session, weather::app::Command},
};

impl Session {
    /// When the user quits, the result is `true`.
    pub(crate) fn run(&mut self, command: Option<Command>) -> bool {
        match command {
            Some(Command::Quit) => return true,
            Some(Command::Browse(url)) => match tuilibr::programs::open(&self.open_program, &url) {
                Ok(()) => self.app.status.text = format!("opened {url}"),
                Err(error) => {
                    tracing::warn!(%error, url, "hand the URL to macOS");
                    // The error of `programs::open` names the program.
                    self.app.status.error = Some(error.to_string());
                }
            },
            Some(Command::Save) => self.save_places(),
            Some(Command::Added { id, lookup }) => self.added(&id, lookup),
            Some(Command::Removed(id)) => {
                if let Err(error) = cache::remove(&self.paths, &id) {
                    tracing::warn!(error = format!("{error:#}"), %id, "remove the cache");
                }
                self.save_places();
            }
            Some(Command::Search(query)) => self.start_search(query),
            Some(Command::Refresh) => self.start_fetch(),
            None => {}
        }
        false
    }

    /// Writes the places to the store at once. If the write fails, the old places stay in the
    /// store, and the error shows. A place that `glisr weather add` wrote in the meantime joins
    /// the list and gets its forecast.
    pub(super) fn save_places(&mut self) {
        let list = match self.store.save_known_places(&self.app.places, &self.known) {
            Ok(list) => list,
            Err(error) => {
                tracing::warn!(error = format!("{error:#}"), "save the places");
                self.app.status.error = Some(format!("{error:#}"));
                return;
            }
        };
        self.known = list.iter().map(Place::id).collect();
        let joined: Vec<Place> = list.iter().skip(self.app.places.len()).cloned().collect();
        if joined.is_empty() {
            return;
        }
        self.app.keep_selection(|app| app.places = list);
        for place in joined {
            self.fetch_place(place);
        }
    }

    /// A new place: the store, the forecast and, for coordinates, the name.
    fn added(&mut self, id: &PlaceId, lookup: bool) {
        self.save_places();
        let Some(place) = self.app.places.iter().find(|place| place.id() == *id) else {
            return;
        };
        let place = place.clone();
        if lookup {
            self.start_lookup(id.clone(), place.latitude, place.longitude);
        }
        self.fetch_place(place);
    }
}
