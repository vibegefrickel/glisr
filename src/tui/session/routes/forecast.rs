//! The daily forecast at the start of the track of the selected adventure. One task at a time
//! asks Open-Meteo and sends `Msg::RouteForecastFetched`. The result stays in memory and is
//! fresh for 1 hour.

use std::time::Instant;

use super::Session;
use crate::{
    meteo::route::{self, Stamp},
    model::{AdventureId, Forecast},
    msg::Msg,
    tui::session::task,
};

impl Session {
    /// Starts the fetch of the selected adventure when its days overlap the forecast days, it
    /// has a track, no fetch runs and it has no fresh result. Without a site, the fetch is off.
    /// Each draw of the tab calls it too, so a failed fetch tries again while the user is idle.
    pub(crate) fn follow_forecast(&mut self) {
        let Some(site) = self.forecast_site.clone() else {
            return;
        };
        let Some(adventure) = self.app.selected() else {
            return;
        };
        let Some(stamp) = Stamp::of(adventure, self.app.today()) else {
            return;
        };
        let id = adventure.id;
        if !route::in_range(stamp.start, stamp.end, self.app.today())
            || !self.app.forecasts.needs(id, stamp, Instant::now())
        {
            return;
        }
        self.app.forecasts.loading = Some(id);
        let past_days = route::past_days(stamp.start, self.app.today());
        let tx = self.tx.clone();
        tokio::spawn(async move {
            let fetch = async move { route::fetch(&site, stamp.point, past_days).await };
            let result = task::caught(fetch).await;
            if let Err(error) = &result {
                tracing::warn!(
                    error,
                    adventure = id.0,
                    "fetch the forecast of an adventure"
                );
            }
            let message = Msg::RouteForecastFetched { id, stamp, result };
            if tx.send(message).is_err() {
                tracing::debug!("the loop ended before the forecast arrived");
            }
        });
    }

    /// A fetch ended. Its result goes into the app, then the selected adventure gets its own
    /// fetch, if it needs one.
    pub(super) fn forecast_fetched(
        &mut self,
        id: AdventureId,
        stamp: Stamp,
        result: Result<Forecast, String>,
    ) -> bool {
        self.app.forecast_fetched(id, stamp, result, Instant::now());
        self.follow_selection();
        true
    }
}
