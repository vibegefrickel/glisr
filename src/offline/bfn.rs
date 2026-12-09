//! The copy of the BfN protected areas into the offline file: the layers `Nationalparke` and
//! `Naturschutzgebiete` of the WFS, page by page. The WFS gives no `numberMatched`, so the first
//! page with fewer features than the page size is the last page.

use std::collections::HashSet;

use anyhow::Context;
use geo::{LineString, MultiPolygon};
use jiff::Timestamp;

use super::{feature::OsmArea, schema, shape::Rings, update::Environment};
use crate::{
    areas::{
        bfn::{self, LAYERS},
        sections::Area,
    },
    model::AreaSource,
};

/// The features of one request. A layer of 9035 features then takes about 19 requests.
const PAGE: usize = 500;

/// The most pages of one layer. A layer of 100,000 areas then still fits.
const MOST_PAGES: usize = 200;

/// The key of the date of the copy in `meta`. `areas::fetch` looks for it.
pub(crate) const META_KEY: &str = "source.bfn";

/// Copies both layers into the new file and writes the date. A failed page fails the step, so
/// the update keeps the old offline file. The result counts the areas of each layer.
pub(super) fn copy(context: &Environment<'_>) -> anyhow::Result<String> {
    copy_pages(context, PAGE)
}

/// `copy` with `page` features per request.
fn copy_pages(context: &Environment<'_>, page: usize) -> anyhow::Result<String> {
    let mut counts = Vec::new();
    for (layer, class) in LAYERS {
        let count = context
            .runtime
            .block_on(copy_layer(context, (layer, class), page))
            .with_context(|| format!("copy the BfN layer {layer}"))?;
        counts.push(format!("{count} {layer}"));
    }
    schema::set_meta(context.connection, META_KEY, &Timestamp::now().to_string())?;
    Ok(counts.join(", "))
}

/// The areas of one layer, written in the order of the pages. The result is their number.
async fn copy_layer(
    context: &Environment<'_>,
    layer: (&str, crate::model::AreaClass),
    page: usize,
) -> anyhow::Result<usize> {
    let mut seen = HashSet::new();
    let (mut written, mut start) = (0, 0);
    // shortcut: the pages come without `SORTBY`, because the gateway of the BfN answers 400 to
    // it (2026-12-09). The WFS orders by OBJECTID, so the pages stay stable. When a copy misses
    // areas, compare the count with the layer in the WMS and sort by OBJECTID.
    for _ in 0..MOST_PAGES {
        let (areas, features) =
            bfn::page(context.client, context.tools.bfn, layer, (start, page)).await?;
        let before = written;
        for area in areas {
            // An area without an id cannot repeat by its id, so it always goes in.
            if area.id.is_empty() || seen.insert(area.id.clone()) {
                schema::insert_area(context.connection, AreaSource::Bfn, record(area))?;
                written += 1;
            }
        }
        if features < page {
            return Ok(written);
        }
        anyhow::ensure!(
            written > before,
            "the page from {start} brings no new area: the WFS ignores STARTINDEX"
        );
        start += features;
    }
    anyhow::bail!("the layer has more than {MOST_PAGES} pages")
}

/// The row of `area`: its polygons as rings of positions.
fn record(area: Area) -> OsmArea {
    OsmArea {
        class: area.class,
        name: area.name,
        area_id: area.id,
        rings: rings(&area.shape),
    }
}

/// The rings of a shape, the outline of each polygon first.
fn rings(shape: &MultiPolygon<f64>) -> Rings {
    let ring = |line: &LineString<f64>| line.coords().map(|at| [at.x, at.y]).collect();
    shape
        .iter()
        .map(|polygon| {
            std::iter::once(polygon.exterior())
                .chain(polygon.interiors())
                .map(ring)
                .collect()
        })
        .collect()
}

/// An offline file below `directory` for the tests of the users: `areas` with their sources, a
/// coverage box `(west, south, east, north)` if any, and the date of a BfN copy if `copy`.
#[cfg(test)]
pub(crate) fn fixture(
    directory: &std::path::Path,
    areas: Vec<Area>,
    (coverage, copy): (Option<[f64; 4]>, bool),
) -> super::Source {
    let paths = crate::paths::Paths::below(directory);
    let path = super::file(&paths);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let connection = schema::create(&path).unwrap();
    for area in areas {
        schema::insert_area(&connection, area.source, record(area)).unwrap();
    }
    if let Some([west, south, east, north]) = coverage {
        let ring = vec![
            [west, south],
            [east, south],
            [east, north],
            [west, north],
            [west, south],
        ];
        schema::insert_coverage(&connection, "test", vec![vec![ring]]).unwrap();
    }
    if copy {
        schema::set_meta(&connection, META_KEY, "2026-12-08T00:00:00Z").unwrap();
    }
    drop(connection);
    super::Source::new(&paths)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::{
        http::server::{Reply, Server},
        offline::{osmium, read::Offline, update::Tools},
    };

    /// A page of features: `(id, name)` with a square polygon, and a feature without a polygon.
    fn page(features: &[(&str, &str)], without_polygon: bool) -> Reply {
        let mut all: Vec<String> = features
            .iter()
            .enumerate()
            .map(|(index, (id, name))| {
                let west = 9.0 + f64::from(u8::try_from(index).unwrap());
                format!(
                    r#"{{"type":"Feature","properties":{{"NAME":"{name}","BFN_ID":"{id}"}},
                    "geometry":{{"type":"Polygon","coordinates":[
                    [[{west},50],[{west},51],[{},51],[{west},50]],
                    [[{west},50.2],[{west},50.4],[{},50.4],[{west},50.2]]]}}}}"#,
                    west + 0.5,
                    west + 0.1
                )
            })
            .collect();
        if without_polygon {
            all.push(r#"{"type":"Feature","properties":{"NAME":"Empty"},"geometry":null}"#.into());
        }
        Reply::ok(format!(r#"{{"features":[{}]}}"#, all.join(",")))
    }

    /// Runs the step with `page_size` against `server` into a new file below `directory`.
    fn run(
        directory: &Path,
        server: &Server,
        runtime: &tokio::runtime::Runtime,
        page_size: usize,
    ) -> (anyhow::Result<String>, std::path::PathBuf) {
        let path = directory.join("osm.sqlite3");
        let connection = schema::create(&path).unwrap();
        let client = crate::http::http_client(std::time::Duration::from_secs(5)).unwrap();
        let tools = Tools {
            osmium: osmium::fake,
            geofabrik: "",
            bfn: &format!("{}/wfs", server.base()),
            dem: "",
        };
        let environment = Environment {
            connection: &connection,
            directory,
            runtime,
            client: &client,
            tools: &tools,
        };
        let result = copy_pages(&environment, page_size);
        (result, path)
    }

    #[test]
    fn both_layers_copy_page_by_page_until_a_short_page() {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let server = runtime.block_on(Server::start(vec![
            ("Nationalparke&STARTINDEX=0", page(&[("1", "Harz")], false)),
            (
                "Naturschutzgebiete&STARTINDEX=0",
                page(&[("2", "Moor"), ("3", "Heide")], true),
            ),
            (
                "Naturschutzgebiete&STARTINDEX=3",
                page(&[("4", "Wald")], false),
            ),
        ]));
        let directory = tempfile::tempdir().unwrap();
        let (result, path) = run(directory.path(), &server, &runtime, 3);
        assert_eq!(result.unwrap(), "1 Nationalparke, 3 Naturschutzgebiete");
        let offline = Offline::open(&path).unwrap().unwrap();
        assert_eq!(offline.counts().unwrap().areas, 4);
        let meta = offline.meta().unwrap();
        assert!(meta.iter().any(|(key, _)| key == META_KEY));
        let rect = geo::Rect::new((9.0, 50.0), (13.0, 51.0));
        let areas = offline.areas(rect, AreaSource::Bfn).unwrap();
        assert_eq!(areas.len(), 4);
        assert_eq!(areas[0].name, "Harz");
        assert_eq!(areas[0].id, "1");
        assert_eq!(areas[0].shape.0[0].interiors().len(), 1);
        let requests = server.requests();
        assert!(requests[0].starts_with("/wfs?SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0"));
        assert_eq!(requests.len(), 3);
    }

    #[test]
    fn a_failed_page_fails_the_step() {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let server = runtime.block_on(Server::start(vec![
            ("Nationalparke", page(&[("1", "Harz")], false)),
            ("Naturschutzgebiete", Reply::status(400)),
        ]));
        let directory = tempfile::tempdir().unwrap();
        let (result, _) = run(directory.path(), &server, &runtime, 2);
        let error = format!("{:#}", result.unwrap_err());
        assert!(error.contains("Naturschutzgebiete"), "{error}");
    }

    #[test]
    fn areas_without_an_id_all_go_in() {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let server = runtime.block_on(Server::start(vec![
            ("Nationalparke", page(&[], false)),
            (
                "Naturschutzgebiete&STARTINDEX=0",
                page(&[("", "Moor"), ("", "Heide")], false),
            ),
            ("Naturschutzgebiete&STARTINDEX=2", page(&[], false)),
        ]));
        let directory = tempfile::tempdir().unwrap();
        let (result, _) = run(directory.path(), &server, &runtime, 2);
        assert_eq!(result.unwrap(), "0 Nationalparke, 2 Naturschutzgebiete");
    }

    #[test]
    fn a_wfs_that_ignores_the_start_index_fails_the_step() {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let full = || page(&[("1", "Harz"), ("2", "Moor")], false);
        let server = runtime.block_on(Server::start(vec![
            ("STARTINDEX=0", full()),
            ("STARTINDEX=2", full()),
        ]));
        let directory = tempfile::tempdir().unwrap();
        let (result, _) = run(directory.path(), &server, &runtime, 2);
        let error = format!("{:#}", result.unwrap_err());
        assert!(error.contains("ignores STARTINDEX"), "{error}");
        assert_eq!(server.requests().len(), 2);
    }

    /// The step against the real WFS into a temporary file, once, by hand:
    /// `cargo test -- --ignored live_copy`.
    #[test]
    #[ignore = "asks the real WFS of the BfN"]
    fn live_copy() {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("osm.sqlite3");
        let connection = schema::create(&path).unwrap();
        let client = crate::http::http_client(crate::areas::overpass::TIMEOUT).unwrap();
        let tools = Tools {
            osmium: osmium::fake,
            geofabrik: "",
            bfn: bfn::WFS,
            dem: "",
        };
        let environment = Environment {
            connection: &connection,
            directory: directory.path(),
            runtime: &runtime,
            client: &client,
            tools: &tools,
        };
        let started = std::time::Instant::now();
        let line = copy(&environment).unwrap();
        drop(connection);
        let size = std::fs::metadata(&path).unwrap().len();
        println!("{line}; {size} bytes; {:?}", started.elapsed());
    }
}
