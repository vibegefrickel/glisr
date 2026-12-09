//! The tile servers of the three map layers and of the overlays, their URLs and their
//! attribution texts.
//!
//! OSM Standard (run by the OSMF) and CyclOSM (run by OpenStreetMap France) follow the tile
//! usage policy of the OSMF: a User-Agent that names the app, a local cache that honours
//! `Cache-Control` and `Expires`, no bulk download and no prefetch, and a visible attribution
//! on the map. glisr asks the WMTS of TopPlusOpen (run by the BKG) in the same way.
//!
//! TopPlusOpen covers Europe. The BKG gives it free under the Datenlizenz Deutschland
//! Namensnennung 2.0 (capabilities of 2026-12-09). The source note names the BKG, the year of
//! the last fetch, the licence and the page of the data sources. The render softens the
//! colours of the tiles, so the note says `modified`.
//!
//! The overlay of the protected areas comes from the WMS 1.3.0 of the BfN, one transparent PNG
//! per tile in EPSG:3857, so it stays in the tile cache with the same expiry. The layer names
//! are the ones of the capabilities of 2026-11-27, and the parameters keep the order `SERVICE`,
//! `REQUEST`, `VERSION`. The overlay asks for two
//! layers, the Nationalparke and the Naturschutzgebiete, and the render tints both in the colour
//! of the areas.
//!
//! The overlay of the marked routes comes from Waymarked Trails, one transparent PNG per tile
//! and kind of route. Its terms (2026-12-09) allow moderate access with a cache and no bulk
//! download. The tiles are CC BY-SA 3.0 DE, and the credit names OSM and the site.

use super::tiles::{MapFrame, TileId};
use crate::{
    areas::bfn,
    model::{Activity, MapLayer},
};

/// The smallest zoom of the overlay of the BfN. One tile with the five layers of the former
/// green overlay took 7.5 s to 15 s at zoom 5, 6.0 s at zoom 6, 3.3 s at zoom 7, 1.0 s at zoom 8, 0.5 s at
/// zoom 9 and 0.2 s at zoom 12 (measured 2026-11-27). The map waits 10 s for a tile.
pub(crate) const OVERLAY_MIN_ZOOM: u8 = 8;

/// A layer of the tile cache: a tile layer of the map, or one half of the overlay of the BfN.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum TileLayer {
    Map(MapLayer),
    /// Naturschutzgebiete, red.
    NatureReserves,
    /// Nationalparke, purple. The other classes of the BfN stay off the map, because their
    /// hatchings and dots hide the map (2026-12-05).
    NationalParks,
    /// The marked routes of one kind from Waymarked Trails.
    Routes(Routes),
}

/// A kind of marked route of Waymarked Trails, one tile layer each.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Routes {
    Hiking,
    Cycling,
    Mtb,
}

impl Routes {
    /// The routes for `activity`: a bike trip on gravel and easy single trails gets the cycling
    /// and the MTB routes.
    pub(crate) const fn of(activity: Activity) -> &'static [Self] {
        match activity {
            Activity::Hike | Activity::Fastpack => &[Self::Hiking],
            Activity::Bike => &[Self::Cycling, Self::Mtb],
        }
    }

    /// The path of the layer on the server of Waymarked Trails.
    const fn path(self) -> &'static str {
        match self {
            Self::Hiking => "hiking",
            Self::Cycling => "cycling",
            Self::Mtb => "mtb",
        }
    }

    /// The name in the legend and in the status row.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Hiking => "Hiking routes",
            Self::Cycling => "Cycling routes",
            Self::Mtb => "MTB routes",
        }
    }
}

/// The URL template of Waymarked Trails. `{route}` is the path of a kind of route.
const WAYMARKED: &str = "https://tile.waymarkedtrails.org/{route}/{z}/{x}/{y}.png";

/// The Referer of the requests to Waymarked Trails: its terms ask for a correct referrer, and the
/// repository of glisr names the app (the maintainer, 2026-12-09).
pub(crate) const WAYMARKED_REFERER: &str = env!("CARGO_PKG_REPOSITORY");

/// The full credit of the routes for the sources page.
pub(crate) const ROUTES_ATTRIBUTION: &str =
    "© waymarkedtrails.org, OSM contributors, CC BY-SA 3.0 DE";

/// The short credit of the routes for the credit row below the map.
pub(crate) const ROUTES_CREDIT: &str = "routes © waymarkedtrails.org";

impl From<MapLayer> for TileLayer {
    fn from(layer: MapLayer) -> Self {
        Self::Map(layer)
    }
}

impl TileLayer {
    /// The directory of the layer in the tile cache.
    pub(crate) const fn key(self) -> &'static str {
        match self {
            Self::Map(layer) => layer.key(),
            Self::NatureReserves => "bfn-nature-reserves",
            Self::NationalParks => "bfn-national-parks",
            Self::Routes(Routes::Hiking) => "waymarked-hiking",
            Self::Routes(Routes::Cycling) => "waymarked-cycling",
            Self::Routes(Routes::Mtb) => "waymarked-mtb",
        }
    }

    /// The layers of the WMS of the BfN, the lowest first. A map layer has none.
    const fn wms_layers(self) -> Option<&'static str> {
        match self {
            Self::Map(_) | Self::Routes(_) => None,
            Self::NatureReserves => Some("Naturschutzgebiete"),
            Self::NationalParks => Some("Nationalparke"),
        }
    }
}

/// The URL template of OSM Standard. The server has one host and no subdomains.
const OSM_STANDARD: &str = "https://tile.openstreetmap.org/{z}/{x}/{y}.png";

/// The URL template of CyclOSM. `{s}` is one of the subdomains `a`, `b` and `c`.
const CYCLOSM: &str = "https://{s}.tile-cyclosm.openstreetmap.fr/cyclosm/{z}/{x}/{y}.png";

/// The URL template of TopPlusOpen in its colour style `web`. The row comes before the column.
const TOPPLUS_OPEN: &str = "https://sgx.geodatenzentrum.de/wmts_topplus_open/tile/1.0.0/web/default/WEBMERCATOR/{z}/{y}/{x}.png";

/// The page of the data sources of TopPlusOpen, which its source note links.
const TOPPLUS_SOURCES: &str =
    "https://sgx.geodatenzentrum.de/web_public/gdz/datenquellen/datenquellen_topplusopen.html";

/// The subdomains of CyclOSM.
const SUBDOMAINS: [&str; 3] = ["a", "b", "c"];

/// The attributions of a layer, the full text first, then shorter forms that keep each name and
/// the licence. `year` is the year of the last fetch of TopPlusOpen.
fn attributions(layer: MapLayer, year: i16) -> Vec<String> {
    match layer {
        MapLayer::OsmStandard => vec![
            "© OpenStreetMap contributors".to_owned(),
            "© OSM contributors".to_owned(),
        ],
        MapLayer::CyclOsm => vec![
            "© OpenStreetMap contributors · CyclOSM & OSM-FR".to_owned(),
            "© OSM contributors · CyclOSM & OSM-FR".to_owned(),
        ],
        MapLayer::TopPlusOpen => vec![
            format!("© BKG ({year}) dl-de/by-2-0, modified, data sources: {TOPPLUS_SOURCES}"),
            format!("© BKG ({year}) dl-de/by-2-0, modified"),
        ],
    }
}

/// The attribution that the map shows below the box: the longest form that fits `width`
/// columns, else the shortest form. The tiles come fresh from the server, so the year of the
/// last fetch is the year of today.
pub(crate) fn attribution(layer: MapLayer, width: usize) -> String {
    let year = jiff::tz::Offset::UTC
        .to_datetime(jiff::Timestamp::now())
        .year();
    attribution_in(layer, width, year)
}

/// `attribution` with the year of the last fetch of TopPlusOpen.
fn attribution_in(layer: MapLayer, width: usize, year: i16) -> String {
    let forms = attributions(layer, year);
    let shortest = forms.last().cloned().unwrap_or_default();
    forms
        .into_iter()
        .find(|form| form.chars().count() <= width)
        .unwrap_or(shortest)
}

/// The URL templates of the layers. A test points each at its local server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Sources {
    osm_standard: String,
    cyclosm: String,
    topplus_open: String,
    /// The WMS of the protected areas of the BfN.
    wms: String,
    /// The routes of Waymarked Trails, with `{route}`.
    waymarked: String,
}

impl Default for Sources {
    fn default() -> Self {
        Self {
            osm_standard: OSM_STANDARD.to_owned(),
            cyclosm: CYCLOSM.to_owned(),
            topplus_open: TOPPLUS_OPEN.to_owned(),
            wms: bfn::WMS.to_owned(),
            waymarked: WAYMARKED.to_owned(),
        }
    }
}

impl Sources {
    /// The templates `<base>/<layer>/{z}/{x}/{y}.png`, the WMS `<base>/wms` and the routes
    /// `<base>/waymarked/<route>/{z}/{x}/{y}.png`, for the test server.
    #[cfg(test)]
    pub(crate) fn below(base: &str) -> Self {
        let template = |layer: MapLayer| format!("{base}/{}/{{z}}/{{x}}/{{y}}.png", layer.key());
        Self {
            osm_standard: template(MapLayer::OsmStandard),
            cyclosm: template(MapLayer::CyclOsm),
            topplus_open: template(MapLayer::TopPlusOpen),
            wms: format!("{base}/wms"),
            waymarked: format!("{base}/waymarked/{{route}}/{{z}}/{{x}}/{{y}}.png"),
        }
    }

    /// The URL of `tile` on the server of `layer`. On CyclOSM, the subdomain changes from tile
    /// to tile, so the requests spread over the servers. The overlay asks the WMS for a
    /// transparent PNG of the box of the tile.
    pub(crate) fn url(&self, layer: impl Into<TileLayer>, tile: TileId) -> String {
        let template = match layer.into() {
            TileLayer::Map(MapLayer::OsmStandard) => &self.osm_standard,
            TileLayer::Map(MapLayer::CyclOsm) => &self.cyclosm,
            TileLayer::Map(MapLayer::TopPlusOpen) => &self.topplus_open,
            TileLayer::Routes(routes) => &self.waymarked.replace("{route}", routes.path()),
            overlay => return self.wms_url(overlay.wms_layers().unwrap_or_default(), tile),
        };
        let subdomain = SUBDOMAINS[usize::try_from((tile.x + tile.y) % 3).unwrap_or_default()];
        template
            .replace("{s}", subdomain)
            .replace("{z}", &tile.zoom.to_string())
            .replace("{x}", &tile.x.to_string())
            .replace("{y}", &tile.y.to_string())
    }

    /// The template of `layer` without the subdomain label `{s}.`, so the three subdomains of
    /// CyclOSM give one server, and the kinds of routes too. The wait after a "blocked" answer
    /// keys on it.
    pub(crate) fn server(&self, layer: impl Into<TileLayer>) -> String {
        match layer.into() {
            TileLayer::Map(MapLayer::OsmStandard) => &self.osm_standard,
            TileLayer::Map(MapLayer::CyclOsm) => &self.cyclosm,
            TileLayer::Map(MapLayer::TopPlusOpen) => &self.topplus_open,
            TileLayer::NatureReserves | TileLayer::NationalParks => &self.wms,
            TileLayer::Routes(_) => &self.waymarked,
        }
        .replace("{s}.", "")
    }

    /// The `GetMap` request of the WMS for `layers` in the box of `tile`.
    fn wms_url(&self, layers: &str, tile: TileId) -> String {
        let (west, south, east, north) = MapFrame::tile_metres(tile);
        format!(
            "{}?SERVICE=WMS&REQUEST=GetMap&VERSION=1.3.0&LAYERS={layers}&STYLES=&CRS=EPSG:3857&BBOX={west:.3},{south:.3},{east:.3},{north:.3}&WIDTH=256&HEIGHT=256&FORMAT=image/png&TRANSPARENT=TRUE",
            self.wms
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TILE: TileId = TileId {
        zoom: 12,
        x: 2170,
        y: 1386,
    };

    #[test]
    fn the_urls_follow_the_templates_of_the_servers() {
        let sources = Sources::default();
        assert_eq!(
            sources.url(MapLayer::OsmStandard, TILE),
            "https://tile.openstreetmap.org/12/2170/1386.png"
        );
        assert_eq!(
            sources.url(MapLayer::CyclOsm, TileId { x: 2171, ..TILE }),
            "https://c.tile-cyclosm.openstreetmap.fr/cyclosm/12/2171/1386.png"
        );
        assert!(
            sources
                .url(MapLayer::CyclOsm, TileId { x: 2172, ..TILE })
                .starts_with("https://a.")
        );
        assert_eq!(
            sources.url(MapLayer::TopPlusOpen, TILE),
            "https://sgx.geodatenzentrum.de/wmts_topplus_open/tile/1.0.0/web/default/WEBMERCATOR/12/1386/2170.png"
        );
    }

    #[test]
    fn a_test_points_each_layer_at_its_server() {
        let sources = Sources::below("http://127.0.0.1:9");
        for layer in MapLayer::ALL {
            assert_eq!(
                sources.url(layer, TILE),
                format!("http://127.0.0.1:9/{}/12/2170/1386.png", layer.key())
            );
        }
    }

    #[test]
    fn the_overlay_asks_the_wms_for_the_box_of_the_tile() {
        let sources = Sources::default();
        let url = sources.url(
            TileLayer::NatureReserves,
            TileId {
                zoom: 1,
                x: 1,
                y: 0,
            },
        );
        assert!(url.starts_with(
            "https://geodienste.bfn.de/ogc/wms/schutzgebiet?SERVICE=WMS&REQUEST=GetMap&VERSION=1.3.0&"
        ));
        assert!(url.contains("LAYERS=Naturschutzgebiete&"));
        assert!(url.contains("CRS=EPSG:3857&BBOX=0.000,0.000,20037508.343,20037508.343"));
        assert!(url.contains("FORMAT=image/png&TRANSPARENT=TRUE"));
        let other = Sources::below("http://127.0.0.1:9").url(TileLayer::NationalParks, TILE);
        assert!(other.starts_with("http://127.0.0.1:9/wms?"));
        assert!(other.contains("LAYERS=Nationalparke&"));
        assert_eq!(TileLayer::from(MapLayer::CyclOsm).key(), "cyclosm");
        assert_ne!(
            TileLayer::NatureReserves.key(),
            TileLayer::NationalParks.key()
        );
    }

    #[test]
    fn each_layer_names_its_sources_in_the_room_of_the_row() {
        assert_eq!(
            attribution(MapLayer::OsmStandard, 200),
            "© OpenStreetMap contributors"
        );
        assert_eq!(attribution(MapLayer::OsmStandard, 20), "© OSM contributors");
        assert!(attribution(MapLayer::CyclOsm, 200).contains("CyclOSM & OSM-FR"));
        assert_eq!(
            attribution(MapLayer::CyclOsm, 40),
            "© OSM contributors · CyclOSM & OSM-FR"
        );
        for layer in MapLayer::ALL {
            assert!(attribution(layer, 10).starts_with('©'));
        }
    }

    #[test]
    fn topplus_open_names_the_bkg_the_year_the_licence_and_the_change() {
        let full = attribution_in(MapLayer::TopPlusOpen, usize::MAX, 2026);
        assert!(full.starts_with("© BKG (2026) dl-de/by-2-0, modified, data sources: https://"));
        assert!(full.ends_with("datenquellen_topplusopen.html"));
        assert_eq!(
            attribution_in(MapLayer::TopPlusOpen, 0, 2027),
            "© BKG (2027) dl-de/by-2-0, modified"
        );
    }

    #[test]
    fn each_kind_of_route_has_its_layer_on_one_server() {
        let sources = Sources::default();
        assert_eq!(
            sources.url(TileLayer::Routes(Routes::Hiking), TILE),
            "https://tile.waymarkedtrails.org/hiking/12/2170/1386.png"
        );
        assert_eq!(
            sources.server(TileLayer::Routes(Routes::Cycling)),
            sources.server(TileLayer::Routes(Routes::Mtb))
        );
        let below = Sources::below("http://127.0.0.1:9");
        assert_eq!(
            below.url(TileLayer::Routes(Routes::Mtb), TILE),
            "http://127.0.0.1:9/waymarked/mtb/12/2170/1386.png"
        );
        assert_eq!(
            TileLayer::Routes(Routes::Cycling).key(),
            "waymarked-cycling"
        );
        assert_eq!(TileLayer::Routes(Routes::Hiking).wms_layers(), None);
        assert_eq!(Routes::of(Activity::Hike), [Routes::Hiking]);
        assert_eq!(Routes::of(Activity::Fastpack), [Routes::Hiking]);
        assert_eq!(Routes::of(Activity::Bike), [Routes::Cycling, Routes::Mtb]);
    }

    #[test]
    fn a_map_layer_has_no_wms_layers() {
        assert_eq!(TileLayer::Map(MapLayer::OsmStandard).wms_layers(), None);
        assert!(TileLayer::NatureReserves.wms_layers().is_some());
    }
}
