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

use super::tiles::TileId;
use crate::model::MapLayer;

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
}

impl Default for Sources {
    fn default() -> Self {
        Self {
            osm_standard: OSM_STANDARD.to_owned(),
            basemap_de: BASEMAP_DE.to_owned(),
            cyclosm: CYCLOSM.to_owned(),
        }
    }
}

impl Sources {
    /// The templates `<base>/<layer>/{z}/{x}/{y}.png`, for the test server.
    #[cfg(test)]
    pub(crate) fn below(base: &str) -> Self {
        let template = |layer: MapLayer| format!("{base}/{}/{{z}}/{{x}}/{{y}}.png", layer.key());
        Self {
            osm_standard: template(MapLayer::OsmStandard),
            basemap_de: template(MapLayer::BasemapDe),
            cyclosm: template(MapLayer::CyclOsm),
        }
    }

    /// The URL of `tile` on the server of `layer`. On CyclOSM, the subdomain changes from tile
    /// to tile, so the requests spread over the servers.
    pub(crate) fn url(&self, layer: MapLayer, tile: TileId) -> String {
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
}
