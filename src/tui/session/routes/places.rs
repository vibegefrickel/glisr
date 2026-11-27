//! The place search of `ob` without a track: a task asks Open-Meteo, as the add dialog of the
//! Weather tab does, and sends the hits to the loop as `Msg::PlacesFound`.

use std::time::Duration;

use crate::{geo::search, http, msg::Msg, tui::session::routes::Session};

/// A single small request, as the search of the Weather tab.
const TIMEOUT: Duration = Duration::from_secs(10);

impl Session {
    /// Enter in the prompt of `ob` with a place name: the search runs in a task.
    pub(super) fn start_place_search(&mut self, query: String) {
        self.app.search_place(query.clone());
        let site = self.place_site.clone();
        let tx = self.tx.clone();
        tokio::spawn(async move {
            let result = async {
                let client = http::http_client(TIMEOUT)?;
                search::search(&client, &site, &query).await
            }
            .await
            .map_err(|error| format!("{error:#}"));
            if tx.send(Msg::PlacesFound { query, result }).is_err() {
                tracing::debug!("the loop ended before the place search of ob");
            }
        });
    }
}
