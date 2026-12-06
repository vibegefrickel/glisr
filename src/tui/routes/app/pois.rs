//! The POIs of the selected adventure. The POIs come from the store. A track without POIs asks the
//! network one time per run, and `r` asks again (`Fetches`). Inside a box of POIs,
//! Enter centres the map on the POI under the cursor and opens its popup, `j` and `k` then move
//! the popup from POI to POI, and `og`, `oo` and `ow` open the POI in Google Maps, on OSM and on
//! its website. `0` in the Map box, Esc in the details and another adventure close the popup and
//! bring the map of the whole track back.

use crate::{
    model::{Adventure, AdventureId, Coordinate, Poi, TrackKind},
    pois::facts,
    tui::routes::app::{App, Command, top_track},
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
    /// The POIs of the track on top, and its kind.
    #[expect(
        clippy::unused_self,
        reason = "the draw, the session and the app read the shown POIs through the app"
    )]
    pub(crate) fn shown_pois<'a>(
        &self,
        adventure: &'a Adventure,
    ) -> Option<(TrackKind, &'a [Poi])> {
        let kind = top_track(adventure)?;
        Some((kind, adventure.track(kind)?.pois.as_slice()))
    }

    /// The POI in the centre of the map of `adventure`, if Enter put one there.
    pub(crate) fn focus_of(&self, adventure: AdventureId) -> Option<&PoiFocus> {
        self.poi_focus
            .as_ref()
            .filter(|focus| focus.adventure == adventure)
    }

    /// Enter on the named POI `index`: the map shows it in its centre. The column scrolls to the
    /// top, so the map shows.
    pub(super) fn focus_poi(&mut self, index: usize) {
        let Some(adventure) = self.selected() else {
            return;
        };
        let Some(poi) = self.focused_pois(adventure).get(index).copied() else {
            return;
        };
        let focus = PoiFocus {
            adventure: adventure.id,
            osm_id: poi.osm_id.clone(),
            at: poi.at,
        };
        self.poi_focus = Some(focus);
        self.reset_map_view();
        // The popup names the POI, and the message row keeps the keys of the popup.
        self.status.text.clear();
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
        let url = maps_url(self.poi_for("og")?.at);
        Some(Command::Open(url))
    }

    /// `oo`: opens the page of the POI under the cursor on openstreetmap.org.
    pub(super) fn open_osm_key(&mut self) -> Option<Command> {
        let url = facts::osm_url(self.poi_for("oo")?);
        Some(Command::Open(url))
    }

    /// `ow`: opens the website of the POI under the cursor. A POI without one shows an error.
    pub(super) fn open_website_key(&mut self) -> Option<Command> {
        let poi = self.poi_for("ow")?;
        let (url, name) = (facts::website(poi).map(str::to_owned), label(poi));
        let Some(url) = url else {
            self.status.error = Some(format!("{name} has no website in OSM."));
            return None;
        };
        Some(Command::Open(url))
    }

    /// The POI under the cursor for the open key `key`, else the error that says how to pick one.
    fn poi_for(&mut self, key: &str) -> Option<&Poi> {
        if self.cursor_poi().is_none() {
            self.status.error = Some(format!(
                "{key} opens a POI: enter a box of POIs with i, then pick a POI."
            ));
        }
        self.cursor_poi()
    }
}
