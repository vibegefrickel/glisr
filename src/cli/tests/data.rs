//! `glisr data update` with the fake osmium and the test server as Geofabrik, and
//! `glisr data status`.

use md5::{Digest, Md5};

use super::*;

const POLY: &str = include_str!("../../offline/fixtures/example.poly");

/// The answers of Geofabrik for one region: the sum, the extract and the polygon.
fn region(path: &'static str, body: &'static str, poly: &'static str) -> Vec<(String, Reply)> {
    let sum = offline::download::hex(&Md5::digest(body));
    vec![
        (
            format!("/{path}-latest.osm.pbf.md5"),
            Reply::ok(format!("{sum}  extract\n")),
        ),
        (
            format!("/{path}-latest.osm.pbf"),
            Reply::ok(body).header("Last-Modified", "Tue, 08 Dec 2026 00:13:57 GMT"),
        ),
        (format!("/{path}.poly"), Reply::ok(poly)),
    ]
}

/// A page of the WFS of the BfN with one invented area.
fn protected_area(name: &str) -> String {
    format!(
        r#"{{"features":[{{"type":"Feature","properties":{{"NAME":"{name}","BFN_ID":"1"}},
        "geometry":{{"type":"Polygon","coordinates":[[[9,50],[9,51],[10,51],[9,50]]]}}}}]}}"#
    )
}

fn data_bench() -> Bench {
    let routes: Vec<(String, Reply)> = [
        region("example", "an invented extract", POLY),
        region("country/other", "another invented extract", POLY),
        region(
            "broken",
            "a third invented extract",
            "broken\n1\nnot a polygon\nEND\nEND\n",
        ),
    ]
    .concat();
    let mut routes: Vec<(&str, Reply)> = routes
        .iter()
        .map(|(pattern, reply)| (pattern.as_str(), reply.clone()))
        .collect();
    routes.push(("Nationalparke", Reply::ok(protected_area("Invented Park"))));
    routes.push((
        "Naturschutzgebiete",
        Reply::ok(protected_area("Invented Moor")),
    ));
    // The tile of the cell N50 E010, which the polygon of the fixture touches. The other cells
    // get the 404 of the test server: no tile.
    routes.push((
        "/Copernicus_DSM_COG_30_N50_00_E010_00_DEM/Copernicus_DSM_COG_30_N50_00_E010_00_DEM.tif",
        Reply::ok(offline::dem::fixture::tile()),
    ));
    Bench::new(routes)
}

/// Writes `config.toml` with the regions.
fn regions(bench: &Bench, regions: &str) {
    std::fs::create_dir_all(&bench.paths.config_dir).unwrap();
    std::fs::write(
        bench.paths.config_file(),
        format!("[offline]\nregions = [{regions}]\n"),
    )
    .unwrap();
}

/// The names of the files and the directories in `dir`, sorted.
fn entries(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// The step names of the report, without the times.
fn steps(output: &str) -> Vec<&str> {
    output
        .lines()
        .map(|line| line.split(": ").next().unwrap())
        .collect()
}

#[test]
fn data_update_builds_the_offline_file_and_removes_the_downloads() {
    let bench = data_bench();
    regions(&bench, "\"example\", \"country/other\"");
    // A region that left the config and a stopped download of an older run.
    let downloads = bench.paths.offline_dir().join("download");
    std::fs::create_dir_all(&downloads).unwrap();
    for name in [
        "gone-latest.osm.pbf",
        "gone.poly",
        "big-latest.osm.pbf.part",
    ] {
        std::fs::write(downloads.join(name), "old").unwrap();
    }
    let (result, output) = bench.run(&["data", "update"], "");
    result.unwrap();
    assert_eq!(
        steps(&output),
        [
            "osmium",
            "download example",
            "download country/other",
            "filter",
            "tags-filter example",
            "tags-filter country/other",
            "merge",
            "export",
            "build",
            "coverage",
            "bfn",
            "dem",
            "clean"
        ]
    );
    assert!(
        output.starts_with("osmium: osmium version 0.0.0 (fake) ("),
        "{output}"
    );
    assert!(
        output.contains("download example: 1 kB, downloaded ("),
        "{output}"
    );
    assert!(
        output.contains("build: 6 POIs, 2 areas, 4 places from 16 features ("),
        "{output}"
    );
    assert!(
        output.contains("coverage: example, country/other ("),
        "{output}"
    );
    assert!(
        output.contains("bfn: 1 Nationalparke, 1 Naturschutzgebiete ("),
        "{output}"
    );
    assert!(output.contains("dem: 1 tiles, 1 new, "), "{output}");
    assert!(output.contains("clean: removed 12 files ("), "{output}");
    assert_eq!(entries(&bench.paths.offline_dir()), ["dem", "osm.sqlite3"]);
    assert_eq!(
        entries(&bench.paths.offline_dir().join("dem")),
        ["N50E010.tif"]
    );
    let (result, status) = bench.run(&["data", "status"], "");
    result.unwrap();
    let lines: Vec<&str> = status.lines().collect();
    assert!(lines[0].starts_with("file      "), "{status}");
    assert!(lines[0].ends_with(" kB)"), "{status}");
    assert!(lines[1].starts_with("source    bfn  20"), "{status}");
    assert_eq!(
        lines[2],
        "source    osm.country/other  2026-12-08T00:13:57Z"
    );
    assert_eq!(lines[3], "source    osm.example  2026-12-08T00:13:57Z");
    assert_eq!(
        lines[4..],
        [
            "POIs      6",
            "areas     4",
            "places    4",
            "coverage  example, country/other"
        ]
    );
}

#[test]
fn a_failed_update_keeps_the_old_file_and_the_next_run_keeps_the_download() {
    let bench = data_bench();
    regions(&bench, "\"example\"");
    bench.run(&["data", "update"], "").0.unwrap();
    regions(&bench, "\"example\", \"broken\"");
    let (result, output) = bench.run(&["data", "update"], "");
    let error = format!("{:#}", result.unwrap_err());
    assert!(error.contains("the step coverage: read "), "{error}");
    assert!(
        error.ends_with(
            "broken.poly: read the section 1: the line \"not a polygon\" is no position"
        ),
        "{error}"
    );
    assert!(
        output.contains("download broken: 1 kB, downloaded ("),
        "{output}"
    );
    let (_, status) = bench.run(&["data", "status"], "");
    assert!(status.ends_with("coverage  example\n"), "{status}");
    let downloads = bench.paths.offline_dir().join("download");
    assert!(downloads.join("broken-latest.osm.pbf").exists());
    regions(&bench, "\"broken\"");
    let (result, output) = bench.run(&["data", "update"], "");
    assert!(result.is_err());
    assert!(
        output.contains("download broken: 1 kB, kept, the MD5 matches ("),
        "{output}"
    );
}

#[test]
fn data_status_without_a_file_names_the_update() {
    let bench = Bench::offline();
    let (result, output) = bench.run(&["data", "status"], "");
    result.unwrap();
    assert!(output.starts_with("No offline file at "), "{output}");
    assert!(output.ends_with("/offline/osm.sqlite3. Run `glisr data update` to build it.\n"));
}
