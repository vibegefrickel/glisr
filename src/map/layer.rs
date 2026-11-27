//! The tile servers of the three layers, their URLs and their attribution texts, pure.
//!
//! OSM Standard (run by the OSMF) and CyclOSM (run by OpenStreetMap France) follow the tile
//! usage policy of the OSMF: a User-Agent that names the app, a local cache that honours
//! `Cache-Control` and `Expires`, no bulk download and no prefetch, and a visible attribution
//! on the map. glisr asks the server of basemap.de (run by the BKG) in the same way.
//!
//! basemap.de covers Germany only. Outside Germany, its tiles are empty or missing, and a
//! missing tile leaves a gap. Its licence is CC BY 4.0. The terms of the BKG ask for a visible
//! source note with the year of the data and a note of the change, because the render softens
//! the colours of the tiles.
//!
//! The overlay of the protected areas comes from the WMS 1.3.0 of the BfN, one transparent PNG
//! per tile in EPSG:3857, so it stays in the tile cache with the same expiry. The layer names
//! are the ones of the capabilities of 2026-11-27, and the parameters keep the order `SERVICE`,
//! `REQUEST`, `VERSION`. Two layers of the cache split
//! the four classes of the "no night" mark from the other classes, so the render tints them in
//! two colours.

use super::tiles::{MapFrame, TileId};
use crate::{areas::bfn, model::MapLayer};

/// The smallest zoom of the overlay of the BfN. One tile with the five layers of `OtherAreas`
/// took 7.5 s to 15 s at zoom 5, 6.0 s at zoom 6, 3.3 s at zoom 7, 1.0 s at zoom 8, 0.5 s at
/// zoom 9 and 0.2 s at zoom 12 (measured 2026-11-27). The map waits 10 s for a tile.
pub(crate) const OVERLAY_MIN_ZOOM: u8 = 8;

/// A layer of the tile cache: a tile layer of the map, or one half of the overlay of the BfN.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum TileLayer {
    Map(MapLayer),
    /// Naturschutzgebiete, Nationalparke and Nationale Naturmonumente.
    NoNight,
    /// The zones of the Biosphaerenreservate, FFH, Vogelschutz, Landschaftsschutz, Naturparke.
    OtherAreas,
}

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
            Self::NoNight => "bfn-no-night",
            Self::OtherAreas => "bfn-areas",
        }
    }

    /// The layers of the WMS of the BfN, the lowest first. A map layer has none.
    const fn wms_layers(self) -> Option<&'static str> {
        match self {
            Self::Map(_) => None,
            Self::NoNight => Some("Naturschutzgebiete,Nationalparke,Nationale_Naturmonumente"),
            Self::OtherAreas => Some(
                "Naturparke,Landschaftsschutzgebiete,Vogelschutzgebiete,Fauna_Flora_Habitat_Gebiete,Biosphaerenreservate_Zonierung",
            ),
        }
    }
}

/// The URL template of OSM Standard. The server has one host and no subdomains.
const OSM_STANDARD: &str = "https://tile.openstreetmap.org/{z}/{x}/{y}.png";

/// The URL template of basemap.de Web Raster grey. The row comes before the column.
const BASEMAP_DE: &str = "https://sgx.geodatenzentrum.de/wmts_basemapde/tile/1.0.0/de_basemapde_web_raster_grau/default/GLOBAL_WEBMERCATOR/{z}/{y}/{x}.png";

/// The URL template of CyclOSM. `{s}` is one of the subdomains `a`, `b` and `c`.
const CYCLOSM: &str = "https://{s}.tile-cyclosm.openstreetmap.fr/cyclosm/{z}/{x}/{y}.png";

/// The subdomains of CyclOSM.
const SUBDOMAINS: [&str; 3] = ["a", "b", "c"];

/// The attributions of a layer, the full text first, then shorter forms that keep each name and
/// the licence. `year` is the year of the data of basemap.de.
fn attributions(layer: MapLayer, year: i16) -> Vec<String> {
    match layer {
        MapLayer::OsmStandard => vec![
            "© OpenStreetMap contributors".to_owned(),
            "© OSM contributors".to_owned(),
        ],
        MapLayer::BasemapDe => vec![
            format!("© GeoBasis-DE / BKG ({year}) CC BY 4.0, modified"),
            format!("© GeoBasis-DE/BKG ({year}) CC BY 4.0, modified"),
        ],
        MapLayer::CyclOsm => vec![
            "© OpenStreetMap contributors · CyclOSM & OSM-FR".to_owned(),
            "© OSM contributors · CyclOSM & OSM-FR".to_owned(),
        ],
    }
}

/// The attribution that the map shows below the box: the longest form that fits `width`
/// columns, else the shortest form. `year` is the year of the data of basemap.de.
pub(crate) fn attribution(layer: MapLayer, width: usize, year: i16) -> String {
    let forms = attributions(layer, year);
    let shortest = forms.last().cloned().unwrap_or_default();
    forms
        .into_iter()
        .find(|form| form.chars().count() <= width)
        .unwrap_or(shortest)
}

/// The URL templates of the layers. A test points both at its local server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Sources {
    osm_standard: String,
    basemap_de: String,
    cyclosm: String,
    /// The WMS of the protected areas of the BfN.
    wms: String,
}

impl Default for Sources {
    fn default() -> Self {
        Self {
            osm_standard: OSM_STANDARD.to_owned(),
            basemap_de: BASEMAP_DE.to_owned(),
            cyclosm: CYCLOSM.to_owned(),
            wms: bfn::WMS.to_owned(),
        }
    }
}

impl Sources {
    /// The templates `<base>/<layer>/{z}/{x}/{y}.png` and the WMS `<base>/wms`, for the test
    /// server.
    #[cfg(test)]
    pub(crate) fn below(base: &str) -> Self {
        let template = |layer: MapLayer| format!("{base}/{}/{{z}}/{{x}}/{{y}}.png", layer.key());
        Self {
            osm_standard: template(MapLayer::OsmStandard),
            basemap_de: template(MapLayer::BasemapDe),
            cyclosm: template(MapLayer::CyclOsm),
            wms: format!("{base}/wms"),
        }
    }

    /// The URL of `tile` on the server of `layer`. On CyclOSM, the subdomain changes from tile
    /// to tile, so the requests spread over the servers. The overlay asks the WMS for a
    /// transparent PNG of the box of the tile.
    pub(crate) fn url(&self, layer: impl Into<TileLayer>, tile: TileId) -> String {
        let layer = match layer.into() {
            TileLayer::Map(layer) => layer,
            overlay => return self.wms_url(overlay.wms_layers().unwrap_or_default(), tile),
        };
        let template = match layer {
            MapLayer::OsmStandard => &self.osm_standard,
            MapLayer::BasemapDe => &self.basemap_de,
            MapLayer::CyclOsm => &self.cyclosm,
        };
        let subdomain = SUBDOMAINS[usize::try_from((tile.x + tile.y) % 3).unwrap_or_default()];
        template
            .replace("{s}", subdomain)
            .replace("{z}", &tile.zoom.to_string())
            .replace("{x}", &tile.x.to_string())
            .replace("{y}", &tile.y.to_string())
    }

    /// The template of `layer` without the subdomain label `{s}.`, so the three subdomains of
    /// CyclOSM give one server. The wait after a "blocked" answer keys on it.
    pub(crate) fn server(&self, layer: impl Into<TileLayer>) -> String {
        match layer.into() {
            TileLayer::Map(MapLayer::OsmStandard) => &self.osm_standard,
            TileLayer::Map(MapLayer::BasemapDe) => &self.basemap_de,
            TileLayer::Map(MapLayer::CyclOsm) => &self.cyclosm,
            TileLayer::NoNight | TileLayer::OtherAreas => &self.wms,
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
            sources.url(MapLayer::BasemapDe, TILE),
            "https://sgx.geodatenzentrum.de/wmts_basemapde/tile/1.0.0/de_basemapde_web_raster_grau/default/GLOBAL_WEBMERCATOR/12/1386/2170.png"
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
            TileLayer::NoNight,
            TileId {
                zoom: 1,
                x: 1,
                y: 0,
            },
        );
        assert!(url.starts_with(
            "https://geodienste.bfn.de/ogc/wms/schutzgebiet?SERVICE=WMS&REQUEST=GetMap&VERSION=1.3.0&"
        ));
        assert!(url.contains("LAYERS=Naturschutzgebiete,Nationalparke,Nationale_Naturmonumente"));
        assert!(url.contains("CRS=EPSG:3857&BBOX=0.000,0.000,20037508.343,20037508.343"));
        assert!(url.contains("FORMAT=image/png&TRANSPARENT=TRUE"));
        let other = Sources::below("http://127.0.0.1:9").url(TileLayer::OtherAreas, TILE);
        assert!(other.starts_with("http://127.0.0.1:9/wms?"));
        assert!(other.contains("Biosphaerenreservate_Zonierung"));
        assert_eq!(TileLayer::from(MapLayer::CyclOsm).key(), "cyclosm");
        assert_ne!(TileLayer::NoNight.key(), TileLayer::OtherAreas.key());
    }

    #[test]
    fn each_layer_names_its_sources_in_the_room_of_the_row() {
        assert_eq!(
            attribution(MapLayer::OsmStandard, 200, 2026),
            "© OpenStreetMap contributors"
        );
        assert_eq!(
            attribution(MapLayer::OsmStandard, 20, 2026),
            "© OSM contributors"
        );
        assert!(attribution(MapLayer::CyclOsm, 200, 2026).contains("CyclOSM & OSM-FR"));
        assert_eq!(
            attribution(MapLayer::CyclOsm, 40, 2026),
            "© OSM contributors · CyclOSM & OSM-FR"
        );
        for layer in MapLayer::ALL {
            assert!(attribution(layer, 10, 2026).starts_with('©'));
        }
    }

    #[test]
    fn basemap_de_names_the_bkg_the_year_the_licence_and_the_change() {
        assert_eq!(
            attribution(MapLayer::BasemapDe, 200, 2026),
            "© GeoBasis-DE / BKG (2026) CC BY 4.0, modified"
        );
        assert_eq!(
            attribution(MapLayer::BasemapDe, 45, 2027),
            "© GeoBasis-DE/BKG (2027) CC BY 4.0, modified"
        );
        assert!(attribution(MapLayer::BasemapDe, 5, 2026).ends_with("CC BY 4.0, modified"));
    }

    #[test]
    fn a_map_layer_has_no_wms_layers() {
        assert_eq!(TileLayer::Map(MapLayer::OsmStandard).wms_layers(), None);
        assert!(TileLayer::NoNight.wms_layers().is_some());
    }
}
