//! The commands of the app state: the quit, the browser, the store and the network tasks of the
//! place edits.

use crate::{
    meteo::cache,
    model::PlaceId,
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
    /// store, and the error shows.
    pub(super) fn save_places(&mut self) {
        if let Err(error) = self.store.save_places(&self.app.places) {
            tracing::warn!(error = format!("{error:#}"), "save the places");
            self.app.status.error = Some(format!("{error:#}"));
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
