//! The place search of `ob` without a track: a task asks Open-Meteo, as the add dialog of the
//! Weather tab does, and sends the hits to the loop as `Msg::PlacesFound`.

use crate::{
    msg::Msg,
    tui::session::{editor, routes::Session},
};

impl Session {
    /// Enter in the prompt of `ob` with a place name: the search runs in a task.
    pub(super) fn start_place_search(&mut self, query: String) {
        self.app.search_place(query.clone());
        let message = |query, result| Msg::PlacesFound { query, result };
        editor::spawn_place_search(
            self.tx.clone(),
            self.place_site.clone(),
            query,
            message,
            self.offline.clone(),
        );
    }
}
