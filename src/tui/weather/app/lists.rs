//! What the panes list: the order of the places, the selected place and its forecast.

use crate::{
    model::{Forecast, Place, PlaceId},
    tui::weather::app::App,
};

impl App {
    /// Sorts the places again: the starred places first, then the others, each group in the order
    /// of the file. The filter ignores case and matches the title and the country.
    pub(super) fn refresh_order(&mut self) {
        let filter = self.filter.text().to_lowercase();
        let matches = |place: &Place| {
            filter.is_empty()
                || place.title().to_lowercase().contains(&filter)
                || place
                    .country
                    .as_ref()
                    .is_some_and(|country| country.to_lowercase().contains(&filter))
        };
        let (starred, others): (Vec<usize>, Vec<usize>) = (0..self.places.len())
            .filter(|&index| matches(&self.places[index]))
            .partition(|&index| self.places[index].starred);
        self.starred = starred.len();
        self.order = starred.into_iter().chain(others).collect();
    }

    /// The place of entry `index` of the list.
    pub(crate) fn place_at(&self, index: usize) -> Option<&Place> {
        self.order
            .get(index)
            .and_then(|&place| self.places.get(place))
    }

    pub(crate) fn selected_place(&self) -> Option<&Place> {
        self.place_at(self.place_cursor)
    }

    /// `None` before the first fetch of the place and without a cache.
    pub(crate) fn forecast(&self, place: &Place) -> Option<&Forecast> {
        self.forecasts.get(&place.id())
    }

    pub(crate) fn selected_forecast(&self) -> Option<&Forecast> {
        self.selected_place().and_then(|place| self.forecast(place))
    }

    /// The forecasts of a fetch replace the old ones. The selection and the scroll stay.
    pub(crate) fn merge_forecasts(&mut self, forecasts: Vec<(PlaceId, Forecast)>) {
        self.forecasts.extend(forecasts);
    }

    /// Runs `change` and sorts the places again. The cursor stays on the same place, also when
    /// the place moves in the list. A place that leaves the list leaves the cursor in range.
    pub(crate) fn keep_selection(&mut self, change: impl FnOnce(&mut Self)) {
        let selected = self.selected_place().map(Place::id);
        change(self);
        self.refresh_order();
        let index = selected.and_then(|id| {
            self.order
                .iter()
                .position(|&place| self.places[place].id() == id)
        });
        let last = self.order.len().saturating_sub(1);
        self.place_cursor = index.unwrap_or(self.place_cursor).min(last);
        self.keep_place_visible();
    }
}
