//! The cursor moves of the place pane and the scroll of the bands of the weather pane.

use crate::tui::weather::{
    app::{App, Command, Pane, PlaceList},
    frame::scroll_to_show,
    keys::Action,
};

impl App {
    pub(super) fn apply_places(&mut self, action: Action) -> Option<Command> {
        let last = self.order.len().saturating_sub(1);
        let half = (self.place_rows / 2).max(1);
        let target = match action {
            Action::Down => (self.place_cursor + 1).min(last),
            Action::Up => self.place_cursor.saturating_sub(1),
            Action::First => 0,
            Action::Last => last,
            Action::HalfPageDown => (self.place_cursor + half).min(last),
            Action::HalfPageUp => self.place_cursor.saturating_sub(half),
            Action::Right | Action::Enter => {
                self.pane = Pane::Weather;
                return None;
            }
            Action::Back if !self.filter.is_empty() => {
                self.set_filter("");
                return None;
            }
            Action::Back => return Some(Command::Quit),
            _ => return None,
        };
        self.select_place(target);
        None
    }

    /// A new place shows its forecast from today.
    pub(crate) const fn select_place(&mut self, target: usize) {
        if target != self.place_cursor {
            self.place_cursor = target;
            self.first_day = 0;
        }
        self.keep_place_visible();
    }

    /// The weather pane shows one band. Every scroll key moves to the next or the previous band.
    pub(super) fn apply_weather(&mut self, action: Action) -> Option<Command> {
        let last = self.last_band();
        let band = match action {
            Action::Down | Action::HalfPageDown => (self.band() + 1).min(last),
            Action::Up | Action::HalfPageUp => self.band().saturating_sub(1),
            Action::First => 0,
            Action::Last => last,
            Action::Left | Action::Back => {
                self.focus_places();
                return None;
            }
            _ => return None,
        };
        self.first_day = band * self.band_days;
        None
    }

    /// The draw tells the days of the forecast and the days of each band. A first day past the
    /// end then moves back to the last day.
    pub(crate) fn bands_drawn(&mut self, days_total: usize, band_days: usize) {
        self.days_total = days_total;
        self.band_days = band_days.max(1);
        self.first_day = self.first_day.min(days_total.saturating_sub(1));
    }

    /// The draw shows no band: the search, no place, no forecast or a pane too short. The first
    /// day stays, so the band comes back when the pane shows it again.
    pub(crate) const fn bands_hidden(&mut self) {
        self.days_total = 0;
    }

    /// The band on the screen: the band that holds the first day. A new width with other days
    /// in each band keeps that day on the screen.
    pub(crate) fn band(&self) -> usize {
        self.first_day / self.band_days.max(1)
    }

    /// The band that holds the last day of the forecast.
    fn last_band(&self) -> usize {
        self.days_total
            .div_ceil(self.band_days.max(1))
            .saturating_sub(1)
    }

    /// The days of the band on the screen, counted from 0 for today.
    pub(crate) fn band_range(&self) -> std::ops::Range<usize> {
        let first = self.band() * self.band_days;
        first.min(self.days_total)..(first + self.band_days).min(self.days_total)
    }

    /// The starred places stay on top, so the scroll counts the places below them only. A compact
    /// list scrolls the starred places with the other places.
    pub(crate) const fn keep_place_visible(&mut self) {
        let line = match self.place_list {
            PlaceList::Compact => self.place_cursor,
            PlaceList::Split if self.place_cursor < self.starred => return,
            PlaceList::Split => self.place_cursor - self.starred,
        };
        self.place_scroll = scroll_to_show(self.place_scroll, line, self.place_rows);
    }
}
