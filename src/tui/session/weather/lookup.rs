//! The search of the add dialog and the lookup of the closest name. Each task sends its answer
//! to the loop as a `Msg`.

use std::time::Duration;

use crate::{
    geo::{reverse, search},
    http,
    model::PlaceId,
    msg::Msg,
    tui::session::weather::Session,
};

/// A single small request, so a slow network gets less room than the fetch of all places.
const TIMEOUT: Duration = Duration::from_secs(10);

impl Session {
    /// Enter in the add dialog: asks Open-Meteo for the places of the text.
    pub(super) fn start_search(&self, query: String) {
        let site = self.search_site.clone();
        let tx = self.tx.clone();
        tokio::spawn(async move {
            let result = async {
                let client = http::http_client(TIMEOUT)?;
                search::search(&client, &site, &query).await
            }
            .await
            .map_err(|error| format!("{error:#}"));
            if tx.send(Msg::SearchFinished { query, result }).is_err() {
                tracing::debug!("the loop ended before the search");
            }
        });
    }

    /// Asks Nominatim once for the closest name of a place that the user added by coordinates.
    pub(super) fn start_lookup(&self, id: PlaceId, latitude: f64, longitude: f64) {
        let site = self.reverse_site.clone();
        let tx = self.tx.clone();
        tokio::spawn(async move {
            let result = async {
                let client = http::http_client(TIMEOUT)?;
                reverse::reverse(&client, &site, latitude, longitude).await
            }
            .await
            .map_err(|error| format!("{error:#}"));
            if tx.send(Msg::NameFound { id, result }).is_err() {
                tracing::debug!("the loop ended before the lookup");
            }
        });
    }
}
