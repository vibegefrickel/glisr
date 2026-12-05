//! The protected areas of the selected adventure. The areas come from the store. A track
//! without areas asks the network one time per run, and `r` asks again (`Fetches`). `za` shows
//! or hides the areas on the map.

use crate::{
    areas::bfn,
    model::{Adventure, AreaSection, TrackKind},
    tui::routes::{
        app::{App, Command, top_track},
        draw,
    },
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

    /// `zl`: shows or hides the legend. The note says when the map has no colour to name.
    pub(crate) fn toggle_legend(&mut self) {
        self.legend = !self.legend;
        let pois = self
            .selected()
            .and_then(|adventure| self.shown_pois(adventure))
            .is_some_and(|(_, pois)| !pois.is_empty());
        let text = if !self.legend {
            "legend: hidden"
        } else if pois || self.area_overlay_shown() {
            "legend: shown on the map"
        } else {
            "legend: no POIs and no areas on the map, nothing to name"
        };
        text.clone_into(&mut self.status.text);
    }

    /// `true` when `za` is on and the track of the adventure can have areas on the map.
    fn area_overlay_shown(&self) -> bool {
        self.area_overlay
            && self
                .selected()
                .and_then(draw::map::bounds)
                .is_some_and(bfn::touches_germany)
    }

    /// `r`: asks the session to fetch the areas and the POIs of the track on top.
    pub(crate) fn fetch_key(&mut self) -> Option<Command> {
        let adventure = self.selected()?;
        let Some(kind) = top_track(adventure) else {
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
        let kind = top_track(adventure)?;
        Some((kind, adventure.track(kind)?.areas.as_slice()))
    }

    /// The store keeps the new areas or POIs, and `adventures` is the new state. The selection,
    /// the line under the cursor and the scroll of the details stay.
    pub(crate) fn areas_stored(&mut self, adventures: Vec<Adventure>) {
        self.reloaded(adventures);
    }
}
