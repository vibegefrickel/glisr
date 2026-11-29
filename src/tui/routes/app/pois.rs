//! The POIs of the selected adventure. The POIs come from the store. A track without POIs asks
//! the network one time per run, and `r` asks again (`Fetches`). On a POI below the map, Enter
//! centres the map on it and `og` opens it in Google Maps. Esc and another adventure bring the
//! map of the whole track back.

use crate::{
    model::{Adventure, AdventureId, Coordinate, Poi, TrackKind},
    tui::routes::app::{App, Command, Stop},
};

/// The POI in the centre of the map after Enter.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PoiFocus {
    pub(crate) adventure: AdventureId,
    pub(crate) osm_id: String,
    pub(crate) at: Coordinate,
}

/// The search URL of Google Maps for a point: `query` takes the latitude and the longitude with
/// a comma, encoded as `%2C`, as the Maps URLs documentation shows.
pub(crate) fn maps_url(at: Coordinate) -> String {
    format!(
        "https://www.google.com/maps/search/?api=1&query={:.6}%2C{:.6}",
        at.latitude, at.longitude
    )
}

/// The name of a POI in the status row, or its category without a name.
fn label(poi: &Poi) -> String {
    poi.name
        .clone()
        .unwrap_or_else(|| poi.category.short().to_owned())
}

impl App {
    /// The POIs of the track of the view, and its kind.
    pub(crate) fn shown_pois<'a>(
        &self,
        adventure: &'a Adventure,
    ) -> Option<(TrackKind, &'a [Poi])> {
        let kind = self.top_track(adventure)?;
        Some((kind, adventure.track(kind)?.pois.as_slice()))
    }

    /// The POI under the cursor of the details.
    pub(crate) fn cursor_poi(&self) -> Option<&Poi> {
        let Some(Stop::Poi(index)) = self.detail_stop() else {
            return None;
        };
        self.shown_pois(self.selected()?)?.1.get(index)
    }

    /// The POI in the centre of the map of `adventure`, if Enter put one there.
    pub(crate) fn focus_of(&self, adventure: AdventureId) -> Option<&PoiFocus> {
        self.poi_focus
            .as_ref()
            .filter(|focus| focus.adventure == adventure)
    }

    /// Enter on the POI `index`: the map shows it in its centre. The column scrolls to the top,
    /// so the map shows.
    pub(super) fn focus_poi(&mut self, index: usize) {
        let Some(adventure) = self.selected() else {
            return;
        };
        let Some(poi) = self
            .shown_pois(adventure)
            .and_then(|(_, pois)| pois.get(index))
        else {
            return;
        };
        let text = format!(
            "map: {} in the centre · Esc shows the whole track",
            label(poi)
        );
        let focus = PoiFocus {
            adventure: adventure.id,
            osm_id: poi.osm_id.clone(),
            at: poi.at,
        };
        self.poi_focus = Some(focus);
        self.reset_map_view();
        self.status.text = text;
        self.detail_scroll = 0;
        self.detail_follow = false;
    }

    /// Esc after Enter on a POI, and `0`: the map shows the whole track again, without a zoom.
    pub(super) fn end_poi_focus(&mut self) {
        self.poi_focus = None;
        self.reset_map_view();
        "map: the whole track".clone_into(&mut self.status.text);
    }

    /// `og`: opens the POI under the cursor in Google Maps.
    pub(super) fn open_maps_key(&mut self) -> Option<Command> {
        let Some(poi) = self.cursor_poi() else {
            self.status.error =
                Some("og opens a POI: move the cursor below the map to a POI first.".to_owned());
            return None;
        };
        Some(Command::Open(maps_url(poi.at)))
    }
}
