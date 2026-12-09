//! The messages of the background tasks.

use jiff::{Timestamp, tz::TimeZone};

use crate::{
    meteo::cache,
    model::{Dropped, Forecast, PlaceId},
    msg::Msg,
    tui::{session::weather::Session, weather::format},
};

impl Session {
    /// A place that the user removed while its fetch ran gets no forecast. The fetch wrote its
    /// cache file already, so the file goes again.
    fn merge_known(&mut self, forecasts: Vec<(PlaceId, Forecast)>) {
        let (known, gone): (Vec<_>, Vec<_>) = forecasts
            .into_iter()
            .partition(|(id, _)| self.app.places.iter().any(|place| place.id() == *id));
        for (id, _) in gone {
            if let Err(error) = cache::remove(&self.paths, &id) {
                tracing::warn!(error = format!("{error:#}"), %id, "remove the cache");
            }
        }
        self.app.merge_forecasts(known);
    }

    /// The next good fetch takes the fetch error from the message row, and no other text.
    fn clear_fetch_error(&mut self) {
        let Some(shown) = self.fetch_error.take() else {
            return;
        };
        if self.app.status.error.as_ref() == Some(&shown) {
            self.app.status.error = None;
        }
    }

    /// When the message changes nothing on the screen, the result is `false`, so the loop does
    /// not draw.
    pub(crate) fn on_message(&mut self, message: Msg) -> bool {
        match message {
            Msg::ForecastsFetched(Ok(fetched)) => {
                tracing::info!(
                    places = fetched.forecasts.len(),
                    dropped = fetched.dropped.len(),
                    "the forecasts arrived"
                );
                self.merge_known(fetched.forecasts);
                self.app.scroll_to_wanted_day(Timestamp::now());
                self.clear_fetch_error();
                let kept = |one: &Dropped| self.app.forecasts.contains_key(&one.id);
                if let Some(text) = format::dropped(&fetched.dropped, kept) {
                    self.fetch_error = Some(text.clone());
                    self.app.status.error = Some(text);
                }
            }
            Msg::ForecastsFetched(Err(error)) => {
                tracing::warn!(%error, "the fetch failed");
                let oldest = self
                    .app
                    .forecasts
                    .values()
                    .map(|forecast| forecast.fetched_at)
                    .min();
                let zone = TimeZone::system();
                let text = format::fetch_error(&error, oldest, (Timestamp::now(), &zone));
                self.fetch_error = Some(text.clone());
                self.app.status.error = Some(text);
            }
            Msg::FetchEnded(number) if number == self.fetches => {
                self.fetch = None;
                self.app.fetching = false;
            }
            // The Routes tab takes `ShapesLoaded`, `MapRendered`, `AreasFetched`, `PoisFetched`,
            // `RouteForecastFetched`, the import and the merge messages, and the Transport tab `TripsFound`
            // and `TransportPlacesFound`.
            Msg::FetchEnded(_)
            | Msg::ShapesLoaded { .. }
            | Msg::MapRendered { .. }
            | Msg::ImportLoaded(_)
            | Msg::ImportDrafted(_)
            | Msg::MergeOverlapRead { .. }
            | Msg::Merged { .. }
            | Msg::TripsFound { .. }
            | Msg::TransportPlacesFound { .. }
            | Msg::AreasFetched { .. }
            | Msg::PoisFetched { .. }
            | Msg::RouteForecastFetched { .. }
            | Msg::SheetWritten(_)
            | Msg::PlacesFound { .. } => {
                return false;
            }
            Msg::SearchFinished { query, result } => {
                return self.app.search_finished(&query, result);
            }
            Msg::NameFound { id, result } => {
                let command = self.app.name_found(&id, result);
                self.run(command);
            }
        }
        true
    }
}
