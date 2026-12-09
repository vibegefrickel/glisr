//! The protected areas of the selected adventure. The areas come from the store. A track
//! without areas asks the network one time per run, and `r` asks again (`Fetches`). `za` shows
//! or hides the areas on the map, and `zt` the marked routes.

use crate::{
    model::{Adventure, AreaSection, TrackKind},
    tui::routes::app::{App, Command},
};

impl App {
    /// `za`: shows or hides the areas on the map.
    pub(crate) fn toggle_areas(&mut self) {
        self.area_overlay = !self.area_overlay;
        let text = if self.area_overlay {
            "protected areas: shown on the map"
        } else {
            "protected areas: hidden on the map"
        };
        text.clone_into(&mut self.status.text);
    }

    /// `zl`: shows or hides the legend in the bottom border of the Map box.
    pub(crate) fn toggle_legend(&mut self) {
        self.legend = !self.legend;
        let text = if self.legend {
            "legend: shown under the map"
        } else {
            "legend: hidden"
        };
        text.clone_into(&mut self.status.text);
    }

    /// `zt`: shows or hides the marked routes of Waymarked Trails on the tile map.
    pub(crate) fn toggle_trails(&mut self) {
        self.trails = !self.trails;
        let text = if self.trails {
            "marked routes: shown on the tile map"
        } else {
            "marked routes: hidden"
        };
        text.clone_into(&mut self.status.text);
    }

    /// `r`: asks the session to fetch the areas and the POIs of the track on top.
    pub(crate) fn fetch_key(&mut self) -> Option<Command> {
        let adventure = self.selected()?;
        let Some(kind) = adventure.top_track() else {
            self.status.error = Some("No track, so no areas and no POIs.".to_owned());
            return None;
        };
        Some(Command::Fetch {
            id: adventure.id,
            kind,
        })
    }

    /// The areas of the track on top, and its kind.
    #[expect(
        clippy::unused_self,
        reason = "the draw and the session read the shown areas through the app"
    )]
    pub(crate) fn shown_areas<'a>(
        &self,
        adventure: &'a Adventure,
    ) -> Option<(TrackKind, &'a [AreaSection])> {
        let kind = adventure.top_track()?;
        Some((kind, adventure.track(kind)?.areas.as_slice()))
    }
}
