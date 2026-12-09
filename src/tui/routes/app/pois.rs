//! The POIs of the selected adventure. The POIs come from the store. A track without POIs asks the
//! network one time per run, and `r` asks again (`Fetches`). Inside a box of POIs, Enter centres
//! the map on the POI under the cursor, opens its popup and gives the Map box the keys. `og`,
//! `oo` and `ow` open the POI in Google Maps, on OSM and on its website, inside the POIs and on
//! the map with the popup. Esc on the map closes the popup, and the map keeps the keys, its zoom
//! and its view. `0` in the Map box and another adventure bring the map of the whole track back.

use ratatui::layout::Position;

use crate::{
    model::{Adventure, AdventureId, Coordinate, Poi, TrackKind},
    pois::facts,
    tui::routes::app::{App, Command, DetailBox, Pane},
};

/// The POI in the centre of the map after Enter.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PoiFocus {
    pub(crate) adventure: AdventureId,
    pub(crate) osm_id: String,
    /// The metre of the pass, because a trail can pass the POI twice.
    pub(crate) at_m: u32,
    pub(crate) at: Coordinate,
}

impl PoiFocus {
    /// `true` when `poi` is the POI of the focus on its pass.
    pub(crate) fn is(&self, poi: &Poi) -> bool {
        poi.key() == (self.osm_id.as_str(), self.at_m)
    }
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
        let kind = adventure.top_track()?;
        Some((kind, adventure.track(kind)?.pois.as_slice()))
    }

    /// The POI in the centre of the map of `adventure`, if Enter put one there.
    pub(crate) fn focus_of(&self, adventure: AdventureId) -> Option<&PoiFocus> {
        self.poi_focus
            .as_ref()
            .filter(|focus| focus.adventure == adventure)
    }

    /// `true` while the map shows the popup of a POI of the selected adventure.
    pub(crate) fn popup_shows(&self) -> bool {
        self.selected()
            .and_then(|adventure| self.focus_of(adventure.id))
            .is_some()
    }

    /// Enter on the row `index` of the focused box: the map shows its first POI in its centre.
    pub(super) fn focus_poi(&mut self, index: usize) {
        let Some(adventure) = self.selected() else {
            return;
        };
        let Some(&poi) = self
            .focused_rows(adventure)
            .get(index)
            .and_then(|row| row.first())
        else {
            return;
        };
        let focus = PoiFocus {
            adventure: adventure.id,
            osm_id: poi.osm_id.clone(),
            at_m: poi.at_m,
            at: poi.at,
        };
        self.focus_on(focus);
    }

    /// The map shows the POI of `focus` in its centre, with its popup. The column scrolls to the
    /// top, so the map shows, and the Map box takes the keys, so the box in focus is in view.
    fn focus_on(&mut self, focus: PoiFocus) {
        self.reset_map_view();
        self.map_view.around = Some(focus.at);
        self.poi_focus = Some(focus);
        // The popup names the POI, and the message row keeps the keys of the popup.
        self.status.text.clear();
        self.pane = Pane::Details;
        self.focus(DetailBox::Map);
        self.in_box = true;
        self.detail_scroll = 0;
        self.detail_follow = false;
    }

    /// A click on a POI of the tile map: as Enter on the POI in its box. The map takes the keys.
    pub(super) fn click_poi(&mut self, osm_id: &str) {
        let Some(adventure) = self.selected() else {
            return;
        };
        let Some(poi) = self
            .shown_pois(adventure)
            .and_then(|(_, pois)| pois.iter().find(|poi| poi.osm_id == osm_id))
        else {
            return;
        };
        let focus = PoiFocus {
            adventure: adventure.id,
            osm_id: poi.osm_id.clone(),
            at_m: poi.at_m,
            at: poi.at,
        };
        self.focus_on(focus);
    }

    /// The OSM id of the POI of the tile map nearest to the cell `position`, within one cell.
    pub(crate) fn poi_at(&self, position: Position) -> Option<String> {
        let drawn = self.map_view.drawn?;
        let (_, pois) = self.shown_pois(self.selected()?)?;
        let cell = (
            f64::from(drawn.frame.width) / f64::from(drawn.cells.0.max(1)),
            f64::from(drawn.frame.height) / f64::from(drawn.cells.1.max(1)),
        );
        let (pan_x, pan_y) = self.map_view.pan;
        // The middle of the cell under the pointer, in pixels of the box without the pan.
        let pointer = (
            (f64::from(position.x) - f64::from(drawn.origin.0) - f64::from(pan_x) + 0.5) * cell.0,
            (f64::from(position.y) - f64::from(drawn.origin.1) - f64::from(pan_y) + 0.5) * cell.1,
        );
        let reach = cell.0.max(cell.1);
        pois.iter()
            .map(|poi| {
                let (x, y) = drawn.frame.pixel(poi.at);
                ((x - pointer.0).hypot(y - pointer.1), poi)
            })
            .filter(|&(distance, _)| distance <= reach)
            .min_by(|left, right| left.0.total_cmp(&right.0))
            .map(|(_, poi)| poi.osm_id.clone())
    }

    /// Esc after Enter on a POI: only the popup closes. The map keeps the keys, its zoom and its
    /// view.
    pub(super) fn close_popup(&mut self) {
        self.poi_focus = None;
    }

    /// `0`: the map shows the whole track again, without a zoom.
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
        let (url, name) = (facts::website(poi), label(poi));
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
                "{key} opens a POI: enter a box of POIs with i, then pick a POI or open its popup."
            ));
        }
        self.cursor_poi()
    }
}
