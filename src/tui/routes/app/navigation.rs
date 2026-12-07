//! The moves of the cursor in the list and the scroll of the details.

use tuilibr::frame::scroll_to_show;

use crate::tui::routes::{
    app::{App, MapView, Pane},
    keys::Action,
};

impl App {
    /// The keys of the list: the cursor moves over the entries of both groups.
    pub(super) fn apply_adventures(&mut self, action: Action) {
        let last = self.order.len().saturating_sub(1);
        let half = (self.rows / 4).max(1);
        let target = match action {
            Action::Down => (self.cursor + 1).min(last),
            Action::Up => self.cursor.saturating_sub(1),
            Action::First => 0,
            Action::Last => last,
            Action::HalfPageDown => (self.cursor + half).min(last),
            Action::HalfPageUp => self.cursor.saturating_sub(half),
            Action::Right | Action::Enter if !self.order.is_empty() => {
                self.pane = Pane::Details;
                return;
            }
            // Esc clears a filter that Enter kept, as in the other tabs.
            Action::Back if !self.filter.is_empty() => {
                self.set_filter("");
                return;
            }
            _ => return,
        };
        self.select(target);
    }

    /// The keys of the details that the boxes leave (`App::box_key`). `Ctrl-d` and `Ctrl-u`
    /// scroll the column, so a long note shows in full. The header stays.
    pub(super) fn apply_details(&mut self, action: Action) {
        let last = self.detail_lines.saturating_sub(self.detail_rows);
        let half = (self.detail_rows / 2).max(1);
        match action {
            Action::HalfPageDown => self.detail_scroll = (self.detail_scroll + half).min(last),
            Action::HalfPageUp => self.detail_scroll = self.detail_scroll.saturating_sub(half),
            Action::Back => self.focus_adventures(),
            _ => {}
        }
    }

    /// When the selected adventure changes, the map shows the whole track again, also after
    /// Enter on a POI. The session calls it after each event and each message, so every path
    /// counts: a key, a click, the filter, `gr`, a merge, a removal and a new adventure. A POI
    /// that left the track on top ends its focus, and the marker stays on the track on top.
    pub(crate) fn follow_selection(&mut self) {
        let selected = self.selected().map(|adventure| adventure.id);
        if selected != self.followed {
            self.followed = selected;
            self.map_view = MapView::default();
        }
        if self
            .poi_focus
            .as_ref()
            .is_some_and(|focus| Some(focus.adventure) != selected)
        {
            self.poi_focus = None;
        }
        if self
            .poi_focus
            .as_ref()
            .is_some_and(|focus| !self.shows_poi(&focus.osm_id))
        {
            self.poi_focus = None;
            self.reset_map_view();
        }
        let length = self
            .selected()
            .and_then(|adventure| adventure.track(adventure.top_track()?))
            .map_or(0, |track| track.stats.distance_m);
        self.profile_marker = self.profile_marker.min(length);
    }

    /// `true` when the track on top of the selected adventure has the POI `osm_id`.
    fn shows_poi(&self, osm_id: &str) -> bool {
        self.selected()
            .and_then(|adventure| self.shown_pois(adventure))
            .is_some_and(|(_, pois)| pois.iter().any(|poi| poi.osm_id == osm_id))
    }

    /// Selects the entry `index`. A new adventure shows its details from the top.
    pub(crate) fn select(&mut self, index: usize) {
        let index = index.min(self.order.len().saturating_sub(1));
        if index != self.cursor {
            self.cursor = index;
            self.reset_details();
        }
        self.keep_cursor_visible();
    }

    /// Scrolls the list so both rows of the selected entry show. The first entry of a group
    /// also shows the heading of its group.
    pub(crate) const fn keep_cursor_visible(&mut self) {
        let line = self.entry_line(self.cursor);
        let first = if self.cursor == 0 || self.cursor == self.planned {
            line - 1
        } else {
            line
        };
        self.scroll = scroll_to_show(self.scroll, line + 1, self.rows);
        self.scroll = scroll_to_show(self.scroll, first, self.rows);
    }
}
