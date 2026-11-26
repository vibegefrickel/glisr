//! The tile servers of the two layers, their URLs and their attribution texts, pure.
//!
//! OpenTopoMap and CyclOSM (run by OpenStreetMap France) follow the tile usage policy of the
//! OSMF: a User-Agent that names the app, a local cache that honours `Cache-Control` and
//! `Expires`, no bulk download and no prefetch, and a visible attribution on the map.

use super::tiles::TileId;
use crate::model::MapLayer;

/// The URL template of OpenTopoMap. `{s}` is one of the subdomains `a`, `b` and `c`.
const OPENTOPOMAP: &str = "https://{s}.tile.opentopomap.org/{z}/{x}/{y}.png";

/// The URL template of CyclOSM.
const CYCLOSM: &str = "https://{s}.tile-cyclosm.openstreetmap.fr/cyclosm/{z}/{x}/{y}.png";

/// The subdomains of both servers.
const SUBDOMAINS: [&str; 3] = ["a", "b", "c"];

/// The attributions of a layer, the text of the server first, then shorter forms that keep each
/// name and the license.
const fn attributions(layer: MapLayer) -> &'static [&'static str] {
    match layer {
        MapLayer::OpenTopoMap => &[
            "Map data: © OpenStreetMap contributors, SRTM | Map style: © OpenTopoMap (CC-BY-SA)",
            "© OpenStreetMap contributors, SRTM · © OpenTopoMap (CC-BY-SA)",
            "© OSM contributors, SRTM · © OpenTopoMap (CC-BY-SA)",
        ],
        MapLayer::CyclOsm => &[
            "© OpenStreetMap contributors · CyclOSM & OSM-FR",
            "© OSM contributors · CyclOSM & OSM-FR",
        ],
    }
}

/// The attribution that the map shows below the box: the longest form that fits `width`
/// columns, else the shortest form.
pub(crate) fn attribution(layer: MapLayer, width: usize) -> &'static str {
    let forms = attributions(layer);
    forms
        .iter()
        .find(|form| form.chars().count() <= width)
        .or_else(|| forms.last())
        .copied()
        .unwrap_or_default()
}

/// The URL templates of the layers. A test points both at its local server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Sources {
    opentopomap: String,
    cyclosm: String,
}

impl Default for Sources {
    fn default() -> Self {
        Self {
            opentopomap: OPENTOPOMAP.to_owned(),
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
            opentopomap: template(MapLayer::OpenTopoMap),
            cyclosm: template(MapLayer::CyclOsm),
        }
    }

    /// The URL of `tile` on the server of `layer`. The subdomain changes from tile to tile, so
    /// the requests spread over the servers.
    pub(crate) fn url(&self, layer: MapLayer, tile: TileId) -> String {
        let template = match layer {
            MapLayer::OpenTopoMap => &self.opentopomap,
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
            sources.url(MapLayer::OpenTopoMap, TILE),
            "https://b.tile.opentopomap.org/12/2170/1386.png"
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
    fn a_test_points_both_layers_at_its_server() {
        let sources = Sources::below("http://127.0.0.1:9");
        assert_eq!(
            sources.url(MapLayer::CyclOsm, TILE),
            "http://127.0.0.1:9/cyclosm/12/2170/1386.png"
        );
    }

    #[test]
    fn each_layer_names_its_sources_in_the_room_of_the_row() {
        assert!(attribution(MapLayer::OpenTopoMap, 200).starts_with("Map data: ©"));
        assert!(attribution(MapLayer::CyclOsm, 200).contains("CyclOSM & OSM-FR"));
        assert_eq!(
            attribution(MapLayer::OpenTopoMap, 70),
            "© OpenStreetMap contributors, SRTM · © OpenTopoMap (CC-BY-SA)"
        );
        for layer in MapLayer::ALL {
            assert!(attribution(layer, 200).contains("OpenStreetMap contributors"));
            assert!(attribution(layer, 10).contains("© OSM contributors"));
        }
    }
}
