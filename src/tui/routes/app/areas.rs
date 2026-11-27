//! The protected areas of the selected adventure. The areas come from the store. A track
//! without areas asks the network one time per run, and `r` asks again (`Fetches`). `ga` shows
//! or hides the areas on the map.

use crate::{
    model::{Adventure, AreaSection, TrackKind},
    tui::routes::app::{App, Command},
};

impl App {
    /// `ga`: shows or hides the areas on the map.
    pub(crate) fn toggle_areas(&mut self) {
        self.area_overlay = !self.area_overlay;
        let text = if self.area_overlay {
            "protected areas: shown on the map"
        } else {
            "protected areas: hidden on the map"
        };
        text.clone_into(&mut self.status.text);
    }

    /// `r`: asks the session to fetch the areas and the POIs of the track of the view.
    pub(crate) fn fetch_key(&mut self) -> Option<Command> {
        let adventure = self.selected()?;
        let Some(kind) = self.top_track(adventure) else {
            self.status.error = Some(format!(
                "No {} track, so no areas and no POIs. Tab shows the other track.",
                self.view.name()
            ));
            return None;
        };
        Some(Command::Fetch {
            id: adventure.id,
            kind,
        })
    }

    /// The areas of the track of the view, and its kind.
    pub(crate) fn shown_areas<'a>(
        &self,
        adventure: &'a Adventure,
    ) -> Option<(TrackKind, &'a [AreaSection])> {
        let kind = self.top_track(adventure)?;
        Some((kind, adventure.track(kind)?.areas.as_slice()))
    }

    /// The store keeps the new areas or POIs, and `adventures` is the new state. The selection,
    /// the line under the cursor and the scroll of the details stay.
    pub(crate) fn areas_stored(&mut self, adventures: Vec<Adventure>) {
        let selected = self.selected().map(|adventure| adventure.id);
        let place = self.cursor_place();
        let (detail_cursor, detail_scroll) = (self.detail_cursor, self.detail_scroll);
        self.adventures = adventures;
        self.refresh_order();
        if let Some(id) = selected
            && self.show(id)
        {
            self.detail_cursor = detail_cursor;
            self.detail_scroll = detail_scroll;
            self.restore_cursor(place);
        }
    }
}
