//! The daily forecasts at the start of the tracks, in memory, one per adventure, and the one
//! fetch that runs.

use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

use jiff::tz::TimeZone;

use super::{App, FETCH_PAUSE};
use crate::{
    meteo::route::{self, Stamp},
    model::{AdventureId, Day, Forecast},
    tui::weather::format,
};

/// A forecast stays fresh for 1 hour. After that, the session asks again.
pub(crate) const FRESH: Duration = Duration::from_hours(1);

/// The last result of the fetch of one adventure.
#[derive(Debug)]
struct Entry {
    stamp: Stamp,
    arrived: Instant,
    result: Result<Forecast, String>,
}

/// The results of the adventures and the adventure of the running fetch.
#[derive(Debug, Default)]
pub(crate) struct Forecasts {
    entries: HashMap<AdventureId, Entry>,
    /// The adventure of the running fetch. One fetch runs at a time.
    pub(crate) loading: Option<AdventureId>,
}

impl Forecasts {
    /// `true` when no fetch runs and `id` has no fresh result for `stamp` at `now`. An error
    /// stays fresh only for `FETCH_PAUSE`, so the box recovers soon after the network returns.
    pub(crate) fn needs(&self, id: AdventureId, stamp: Stamp, now: Instant) -> bool {
        self.loading.is_none()
            && !self.entries.get(&id).is_some_and(|entry| {
                let fresh = if entry.result.is_ok() {
                    FRESH
                } else {
                    FETCH_PAUSE
                };
                entry.stamp == stamp && now.duration_since(entry.arrived) < fresh
            })
    }
}

/// What the Forecast box of an adventure shows.
#[derive(Debug, PartialEq)]
pub(crate) enum ForecastState<'a> {
    /// The adventure has no start date.
    NoDates,
    /// The days of the adventure are outside the 16 days of the forecast.
    OutOfRange,
    /// The adventure has no track, so the forecast has no place.
    NoTrack,
    /// The fetch runs, or waits for the fetch of another adventure.
    Loading,
    /// The fetch failed with this text.
    Failed(&'a str),
    /// The forecast days inside the days of the adventure.
    Days(Vec<&'a Day>),
}

impl App {
    /// The state of the forecast of `adventure`. A result of the current days and track shows,
    /// also while the next fetch runs. An unknown adventure has no dates.
    pub(crate) fn forecast(&self, adventure: AdventureId) -> ForecastState<'_> {
        let Some(found) = self.adventure_by_id(adventure) else {
            return ForecastState::NoDates;
        };
        let Some((start, end)) = route::days(found, self.today()) else {
            return ForecastState::NoDates;
        };
        let stamp = Stamp::of(found, self.today());
        let entry = self
            .forecasts
            .entries
            .get(&adventure)
            .filter(|entry| Some(entry.stamp) == stamp);
        if let Some(entry) = entry {
            return match &entry.result {
                Err(error) => ForecastState::Failed(error),
                Ok(forecast) => ForecastState::Days(
                    forecast
                        .days
                        .iter()
                        .filter(|day| entry.stamp.contains(day.date))
                        .collect(),
                ),
            };
        }
        if !route::in_range(start, end, self.today()) {
            return ForecastState::OutOfRange;
        }
        if stamp.is_none() {
            return ForecastState::NoTrack;
        }
        ForecastState::Loading
    }

    /// The zone of the place at the start of the track of `adventure`, from its forecast, else
    /// the zone of the Mac. The sun times of a trip abroad need the zone of the place.
    pub(crate) fn sun_zone(&self, adventure: AdventureId) -> TimeZone {
        // A forecast of another start, before a new track, has the zone of another place.
        let stamp = self
            .adventure_by_id(adventure)
            .and_then(|found| Stamp::of(found, self.today()));
        self.forecasts
            .entries
            .get(&adventure)
            .filter(|entry| Some(entry.stamp) == stamp)
            .and_then(|entry| entry.result.as_ref().ok())
            .map_or_else(|| self.zone.clone(), format::zone)
    }

    /// The fetch of `id` ended. The result for an adventure that changed its days or its track
    /// meanwhile, or that is gone, drops.
    pub(crate) fn forecast_fetched(
        &mut self,
        id: AdventureId,
        stamp: Stamp,
        result: Result<Forecast, String>,
        now: Instant,
    ) {
        self.forecasts.loading = None;
        let today = self.today();
        let current = self
            .adventure_by_id(id)
            .and_then(|adventure| Stamp::of(adventure, today));
        if current != Some(stamp) {
            tracing::debug!(adventure = id.0, "drop the forecast of a changed adventure");
            return;
        }
        let entry = Entry {
            stamp,
            arrived: now,
            result,
        };
        self.forecasts.entries.insert(id, entry);
    }
}

#[cfg(test)]
mod tests {
    use jiff::{ToSpan, civil::Date};

    use super::*;
    use crate::tui::{routes::app::tests::app, weather::app::tests::forecast};

    const RIDGE: AdventureId = AdventureId(1);

    /// The app with the dates of the ridge trip from `start` for `days` days.
    fn dated(start: Date, days: i64) -> App {
        let mut app = app();
        let ridge = &mut app.adventures[0];
        ridge.start_date = Some(start);
        ridge.end_date = Some(start.saturating_add((days - 1).days()));
        app
    }

    fn stamp(app: &App) -> Stamp {
        Stamp::of(&app.adventures[0], app.today()).unwrap()
    }

    #[test]
    fn the_days_of_the_adventure_show_and_the_others_not() {
        let start = jiff::civil::date(2026, 11, 20);
        let mut app = dated(start, 2);
        let stamp = stamp(&app);
        app.forecast_fetched(RIDGE, stamp, Ok(forecast(4)), Instant::now());
        let ForecastState::Days(days) = app.forecast(RIDGE) else {
            panic!("no days: {:?}", app.forecast(RIDGE));
        };
        let dates: Vec<Date> = days.iter().map(|day| day.date).collect();
        assert_eq!(dates, [start, jiff::civil::date(2026, 11, 21)]);
    }

    #[test]
    fn a_failed_fetch_shows_its_error() {
        let mut app = dated(jiff::civil::date(2026, 11, 20), 1);
        let stamp = stamp(&app);
        app.forecasts.loading = Some(RIDGE);
        app.forecast_fetched(RIDGE, stamp, Err("no network".to_owned()), Instant::now());
        assert_eq!(app.forecast(RIDGE), ForecastState::Failed("no network"));
        assert_eq!(app.forecasts.loading, None);
    }

    #[test]
    fn the_result_of_a_changed_adventure_drops() {
        let mut app = dated(jiff::civil::date(2026, 11, 20), 1);
        let old = stamp(&app);
        app.adventures[0].end_date = Some(jiff::civil::date(2026, 11, 22));
        app.forecast_fetched(RIDGE, old, Ok(forecast(4)), Instant::now());
        assert!(app.forecasts.entries.is_empty());
        app.forecast_fetched(AdventureId(99), old, Ok(forecast(4)), Instant::now());
        assert!(app.forecasts.entries.is_empty());
    }

    #[test]
    fn a_result_of_other_dates_does_not_show() {
        let today = app().today();
        let mut app = dated(today, 1);
        let old = stamp(&app);
        app.forecast_fetched(RIDGE, old, Ok(forecast(4)), Instant::now());
        app.adventures[0].end_date = Some(today.saturating_add(1.days()));
        assert_eq!(app.forecast(RIDGE), ForecastState::Loading);
    }

    #[test]
    fn the_states_without_a_result() {
        let mut app = app();
        assert_eq!(app.forecast(AdventureId(2)), ForecastState::NoDates);
        assert_eq!(app.forecast(AdventureId(99)), ForecastState::NoDates);
        assert_eq!(app.forecast(RIDGE), ForecastState::OutOfRange);
        let today = app.today();
        app.adventures[0].start_date = Some(today);
        app.adventures[0].end_date = None;
        assert_eq!(app.forecast(RIDGE), ForecastState::Loading);
        app.adventures[0].tracks.clear();
        assert_eq!(app.forecast(RIDGE), ForecastState::NoTrack);
    }

    #[test]
    fn a_result_is_fresh_for_one_hour() {
        let mut app = dated(jiff::civil::date(2026, 11, 20), 1);
        let stamp = stamp(&app);
        let arrived = Instant::now();
        assert!(app.forecasts.needs(RIDGE, stamp, arrived));
        app.forecast_fetched(RIDGE, stamp, Ok(forecast(4)), arrived);
        assert!(!app.forecasts.needs(RIDGE, stamp, arrived + FRESH / 2));
        assert!(app.forecasts.needs(RIDGE, stamp, arrived + FRESH));
        app.forecasts.loading = Some(AdventureId(3));
        assert!(!app.forecasts.needs(RIDGE, stamp, arrived + FRESH));
    }

    #[test]
    fn an_error_is_fresh_only_for_the_fetch_pause() {
        let mut app = dated(jiff::civil::date(2026, 11, 20), 1);
        let stamp = stamp(&app);
        let arrived = Instant::now();
        app.forecast_fetched(RIDGE, stamp, Err("no network".to_owned()), arrived);
        assert!(!app.forecasts.needs(RIDGE, stamp, arrived + FETCH_PAUSE / 2));
        assert!(app.forecasts.needs(RIDGE, stamp, arrived + FETCH_PAUSE));
    }
}
