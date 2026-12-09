//! The fetch of all places: one request to Open-Meteo, then the cache files. The task sends
//! the result to the loop as `Msg::ForecastsFetched`.

use tokio::task::JoinHandle;

use crate::{
    meteo::update::fetch_and_cache,
    model::Place,
    msg::Msg,
    tui::session::{task, weather::Session},
};

impl Session {
    /// One fetch at a time. Without places, there is nothing to fetch. A task that ended
    /// without its `FetchEnded`, after a panic, does not block the next fetch.
    pub(crate) fn start_fetch(&mut self) {
        let running = self
            .fetch
            .as_ref()
            .is_some_and(|fetch| !fetch.is_finished());
        if self.app.places.is_empty() || running {
            return;
        }
        self.fetches += 1;
        self.app.fetching = true;
        self.fetch = Some(self.spawn_fetch(self.app.places.clone(), Some(self.fetches)));
    }

    /// A new place gets its forecast at once, also while the fetch of all places runs.
    pub(super) fn fetch_place(&self, place: Place) {
        self.spawn_fetch(vec![place], None);
    }

    /// The fetch of all places sends `Msg::FetchEnded` with its number last. `fetch_place` has
    /// no number and does not.
    fn spawn_fetch(&self, places: Vec<Place>, number: Option<u64>) -> JoinHandle<()> {
        let days = self.forecast_days;
        let site = self.site.clone();
        let paths = self.paths.clone();
        let tx = self.tx.clone();
        tokio::spawn(async move {
            // A panic of the fetch still sends both messages, so `fetching` ends.
            let result =
                task::caught(async move { fetch_and_cache(&site, &places, days, &paths).await })
                    .await;
            if tx.send(Msg::ForecastsFetched(result)).is_err() {
                tracing::debug!("the loop ended before the fetch");
            }
            if let Some(number) = number
                && tx.send(Msg::FetchEnded(number)).is_err()
            {
                tracing::debug!("the loop ended before the end of the fetch");
            }
        })
    }
}
