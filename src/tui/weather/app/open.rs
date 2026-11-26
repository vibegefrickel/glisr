//! `gw` of the Routes tab: the Weather tab selects the place of a start point, or adds it, and
//! scrolls to the start day of a planned trip when the forecast of the place has that day.

use jiff::{Timestamp, civil::Date};

use crate::{
    model::{Place, PlaceId},
    tui::weather::{
        app::{App, Command},
        format,
    },
};

impl App {
    /// Selects the place with the id of `place`, or adds `place` at the end of its group. The
    /// forecast shows from today, or from `day` when the forecast has it. A new place gives
    /// `Command::Added`, and a place without a name asks Nominatim for one.
    pub(crate) fn open_place(
        &mut self,
        place: &Place,
        day: Option<Date>,
        now: Timestamp,
    ) -> Option<Command> {
        let id = place.id();
        let command = if self.has_place(&id) {
            self.show_place(&id);
            None
        } else {
            Some(self.push_place(place, place.name.is_none()))
        };
        self.first_day = 0;
        self.wanted_day = day.map(|day| (id, day));
        self.scroll_to_wanted_day(now);
        command
    }

    /// Puts the cursor on the place `id`. A filter that hides it clears.
    fn show_place(&mut self, id: &PlaceId) {
        let position = |app: &Self| {
            app.order
                .iter()
                .position(|&entry| app.places[entry].id() == *id)
        };
        if position(self).is_none() {
            self.set_filter("");
        }
        if let Some(index) = position(self) {
            self.select_place(index);
        }
        self.focus_places();
    }

    /// Scrolls to the wanted day when the selected place has its forecast. A forecast without
    /// that day, or another selected place, ends the wait.
    pub(crate) fn scroll_to_wanted_day(&mut self, now: Timestamp) {
        let Some((id, day)) = &self.wanted_day else {
            return;
        };
        if self.selected_place().map(Place::id).as_ref() != Some(id) {
            self.wanted_day = None;
            return;
        }
        let Some(forecast) = self.forecasts.get(id) else {
            return;
        };
        if let Some(offset) = format::day_offset(forecast, now, *day) {
            self.first_day = offset;
        }
        self.wanted_day = None;
    }
}
