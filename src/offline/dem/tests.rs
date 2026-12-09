use std::io::Cursor;

use super::{
    fixture::{tile, tile_from},
    *,
};
use crate::{
    http::server::{Reply, Server},
    model::Coordinate,
    offline::{download, osmium, schema, update::Tools},
};

fn at(latitude: f64, longitude: f64) -> Coordinate {
    Coordinate {
        latitude,
        longitude,
    }
}

/// One rectangle as the rings of a coverage.
fn rectangle(west: f64, south: f64, east: f64, north: f64) -> shape::Rings {
    vec![vec![vec![
        [west, south],
        [east, south],
        [east, north],
        [west, north],
        [west, south],
    ]]]
}

fn cells_of(rings: &shape::Rings) -> Vec<Cell> {
    cells(&[shape::multi_polygon(rings)])
}

#[test]
fn a_cell_has_the_name_of_the_bucket() {
    assert_eq!(
        url("https://example.org", (50, 10)),
        "https://example.org/Copernicus_DSM_COG_30_N50_00_E010_00_DEM/Copernicus_DSM_COG_30_N50_00_E010_00_DEM.tif"
    );
    assert_eq!(file_name((50, 10)), "N50E010.tif");
    assert_eq!(file_name((-1, -2)), "S01W002.tif");
    assert_eq!(cell_of(-0.5, -0.5), (-1, -1));
}

#[test]
fn the_cells_are_those_that_the_shapes_touch() {
    let cells = cells_of(&rectangle(9.5, 49.5, 10.5, 50.5));
    assert_eq!(cells, [(49, 9), (49, 10), (50, 9), (50, 10)]);
    assert_eq!(cells_of(&rectangle(10.0, 50.0, 11.0, 51.0)), [(50, 10)]);
    assert!(cells_of(&Vec::new()).is_empty());
}

#[test]
fn a_tile_decodes_with_its_grid() {
    let grid = decode::decode(Cursor::new(tile())).unwrap();
    assert_eq!((grid.west, grid.north), (10.0, 51.0));
    assert_eq!((grid.width, grid.height), (4, 2));
    assert_eq!(grid.values[5], 110.0);
    // The tiepoint (10, 51) is the centre of pixel (0, 0): a pixel centre gives its own value.
    assert_eq!(grid.elevation(at(51.0, 10.0)), Some(0.0));
    assert_eq!(grid.elevation(at(50.75, 10.25)), Some(110.0));
    let value = grid.elevation(at(50.75, 10.375)).unwrap();
    assert!((value - 115.0).abs() < 1e-9, "{value}");
}

#[test]
fn a_file_that_is_no_tile_is_an_error() {
    decode::decode(Cursor::new(b"not a tiff".to_vec())).unwrap_err();
}

fn write_tile(directory: &Path, cell: Cell) {
    std::fs::write(
        directory.join(file_name(cell)),
        tile_from(f64::from(cell.1)),
    )
    .unwrap();
}

#[test]
fn the_tiles_read_the_cell_of_a_point_and_miss_without_a_file() {
    let dir = tempfile::tempdir().unwrap();
    write_tile(dir.path(), (50, 10));
    std::fs::write(dir.path().join(file_name((50, 11))), b"broken").unwrap();
    let mut tiles = Tiles::new(dir.path());
    let value = tiles.elevation(at(50.9, 10.1)).unwrap();
    assert!(value >= 0.0, "{value}");
    assert_eq!(tiles.elevation(at(50.9, 11.1)), None);
    assert_eq!(tiles.elevation(at(49.9, 10.1)), None);
    assert_eq!(
        Tiles::new(&dir.path().join("none")).elevation(at(50.9, 10.1)),
        None
    );
}

#[test]
fn the_tiles_keep_a_few_cells_in_memory() {
    let dir = tempfile::tempdir().unwrap();
    for longitude in 10..16 {
        write_tile(dir.path(), (50, longitude));
    }
    let mut tiles = Tiles::new(dir.path());
    for longitude in 10..15 {
        assert!(
            tiles
                .elevation(at(50.9, f64::from(longitude) + 0.1))
                .is_some()
        );
    }
    std::fs::remove_file(dir.path().join(file_name((50, 10)))).unwrap();
    std::fs::remove_file(dir.path().join(file_name((50, 14)))).unwrap();
    // The cell 14 is still in memory. The cell 10 went out, so its read finds no file.
    assert!(tiles.elevation(at(50.9, 14.1)).is_some());
    assert_eq!(tiles.elevation(at(50.9, 10.1)), None);
}

/// Runs the step on a coverage of the squares and gives its line and the requests of the server.
fn run_step(
    directory: &Path,
    rings: &shape::Rings,
    routes: Vec<(&str, Reply)>,
) -> (String, Vec<String>) {
    let runtime = crate::runtime().unwrap();
    let server = runtime.block_on(Server::start(routes));
    let file = directory.join("osm.sqlite3.new");
    if file.exists() {
        std::fs::remove_file(&file).unwrap();
    }
    let connection = schema::create(&file).unwrap();
    schema::insert_coverage(&connection, "example", rings.clone()).unwrap();
    let client = download::client().unwrap();
    let tools = Tools {
        osmium: osmium::fake,
        geofabrik: "",
        bfn: "",
        dem: server.base(),
    };
    let context = Environment {
        connection: &connection,
        directory,
        runtime: &runtime,
        client: &client,
        tools: &tools,
    };
    let line = download(&context).unwrap();
    (line, server.requests())
}

const N50E010: &str =
    "/Copernicus_DSM_COG_30_N50_00_E010_00_DEM/Copernicus_DSM_COG_30_N50_00_E010_00_DEM.tif";
const N50E011: &str =
    "/Copernicus_DSM_COG_30_N50_00_E011_00_DEM/Copernicus_DSM_COG_30_N50_00_E011_00_DEM.tif";
const N50E012: &str =
    "/Copernicus_DSM_COG_30_N50_00_E012_00_DEM/Copernicus_DSM_COG_30_N50_00_E012_00_DEM.tif";

#[test]
fn the_step_downloads_the_missing_tiles_and_keeps_the_present_ones() {
    let dir = tempfile::tempdir().unwrap();
    let routes = || {
        vec![
            (N50E010, Reply::ok(tile())),
            (N50E011, Reply::status(404)),
            (N50E012, Reply::status(403)),
        ]
    };
    let coverage = rectangle(10.2, 50.2, 12.8, 50.8);
    let (line, requests) = run_step(dir.path(), &coverage, routes());
    assert!(line.starts_with("1 tiles, 1 new, "), "{line}");
    assert_eq!(requests, [N50E010, N50E011, N50E012]);
    let path = dir.path().join("dem/N50E010.tif");
    assert_eq!(std::fs::read(&path).unwrap(), tile());
    assert_eq!(entries(&dir.path().join("dem")), ["N50E010.tif"]);
    let (line, requests) = run_step(dir.path(), &coverage, routes());
    assert!(line.starts_with("1 tiles, 0 new, "), "{line}");
    assert_eq!(requests, [N50E011, N50E012]);
}

#[test]
fn a_failed_tile_counts_and_leaves_no_part_file() {
    let dir = tempfile::tempdir().unwrap();
    let coverage = rectangle(10.2, 50.2, 11.8, 50.8);
    let routes = vec![(N50E010, Reply::status(500)), (N50E011, Reply::ok(tile()))];
    let (line, _) = run_step(dir.path(), &coverage, routes);
    assert!(
        line.starts_with("1 tiles, 1 new, 1 failed, 0 removed, "),
        "{line}"
    );
    assert_eq!(entries(&dir.path().join("dem")), ["N50E011.tif"]);
}

#[test]
fn an_answer_that_is_no_tiff_counts_as_failed_and_writes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let coverage = rectangle(10.2, 50.2, 10.8, 50.8);
    let portal = Reply::ok("<html><body>Log in to the WLAN</body></html>");
    let (line, _) = run_step(dir.path(), &coverage, vec![(N50E010, portal)]);
    assert!(
        line.starts_with("0 tiles, 0 new, 1 failed, 0 removed, "),
        "{line}"
    );
    assert!(entries(&dir.path().join("dem")).is_empty());
}

#[test]
fn a_present_file_that_is_no_tiff_downloads_again() {
    let dir = tempfile::tempdir().unwrap();
    let tiles = dir.path().join("dem");
    std::fs::create_dir_all(&tiles).unwrap();
    std::fs::write(
        tiles.join("N50E010.tif"),
        b"<html>an old portal page</html>",
    )
    .unwrap();
    let coverage = rectangle(10.2, 50.2, 10.8, 50.8);
    let (line, requests) = run_step(dir.path(), &coverage, vec![(N50E010, Reply::ok(tile()))]);
    assert!(
        line.starts_with("1 tiles, 1 new, 0 failed, 0 removed, "),
        "{line}"
    );
    assert_eq!(requests.len(), 1);
    assert_eq!(std::fs::read(tiles.join("N50E010.tif")).unwrap(), tile());
}

#[test]
fn a_bad_file_of_a_cell_without_land_goes_away() {
    let dir = tempfile::tempdir().unwrap();
    let tiles = dir.path().join("dem");
    std::fs::create_dir_all(&tiles).unwrap();
    std::fs::write(
        tiles.join("N50E010.tif"),
        b"<html>an old portal page</html>",
    )
    .unwrap();
    let coverage = rectangle(10.2, 50.2, 10.8, 50.8);
    let (line, _) = run_step(dir.path(), &coverage, vec![(N50E010, Reply::status(404))]);
    assert!(
        line.starts_with("0 tiles, 0 new, 0 failed, 0 removed, "),
        "{line}"
    );
    assert!(entries(&tiles).is_empty());
}

#[test]
fn the_step_removes_the_tiles_outside_the_coverage_by_name() {
    let dir = tempfile::tempdir().unwrap();
    let tiles = dir.path().join("dem");
    std::fs::create_dir_all(&tiles).unwrap();
    write_tile(&tiles, (50, 10));
    write_tile(&tiles, (49, 9));
    std::fs::write(tiles.join("notes.txt"), b"keep").unwrap();
    let coverage = rectangle(10.2, 50.2, 10.8, 50.8);
    let (line, requests) = run_step(dir.path(), &coverage, vec![]);
    assert!(
        line.starts_with("1 tiles, 0 new, 0 failed, 1 removed, "),
        "{line}"
    );
    assert!(requests.is_empty());
    assert_eq!(entries(&tiles), ["N50E010.tif", "notes.txt"]);
}

/// A crash during a tile write leaves a temp file. The next step removes it after an hour, and
/// a younger one can belong to a second update that still runs. The `.tif.part` of an older
/// release goes at once.
#[test]
fn the_step_removes_the_old_temp_files_of_the_tiles() {
    let dir = tempfile::tempdir().unwrap();
    let tiles = dir.path().join("dem");
    std::fs::create_dir_all(&tiles).unwrap();
    write_tile(&tiles, (50, 10));
    let write = |name: &str, age: std::time::Duration| {
        let path = tiles.join(name);
        std::fs::write(&path, b"II*\0cut").unwrap();
        let file = std::fs::File::options().write(true).open(&path).unwrap();
        file.set_modified(std::time::SystemTime::now() - age)
            .unwrap();
    };
    write(
        ".N50E010.tif.1234.0.tmp",
        std::time::Duration::from_hours(2),
    );
    write(".N50E010.tif.1234.1.tmp", std::time::Duration::ZERO);
    write("N50E011.tif.part", std::time::Duration::ZERO);
    let coverage = rectangle(10.2, 50.2, 10.8, 50.8);
    run_step(dir.path(), &coverage, vec![]);
    assert_eq!(entries(&tiles), [".N50E010.tif.1234.1.tmp", "N50E010.tif"]);
}

fn entries(directory: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(directory)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// Needs the network: one real tile of the bucket, N50 E010, into a temporary directory. It
/// proves that `tiff` decodes the Deflate with the floating-point predictor.
#[test]
#[ignore = "downloads 3.7 MB from the bucket of the Copernicus DEM"]
fn a_real_tile_decodes_with_the_predictor_three() {
    let dir = tempfile::tempdir().unwrap();
    let runtime = crate::runtime().unwrap();
    let client = download::client().unwrap();
    let path = dir.path().join("N50E010.tif");
    let length = runtime
        .block_on(fetch(&client, &url(BASE_URL, (50, 10)), &path))
        .unwrap();
    assert!(length.is_some_and(|length| length > 3_000_000));
    let grid = decode::decode(std::fs::File::open(&path).unwrap()).unwrap();
    assert_eq!((grid.west, grid.north), (10.0, 51.0));
    assert_eq!(grid.values.len(), grid.width * grid.height);
    // Eisenach lies at about 210 m.
    let value = grid.elevation(at(50.9747, 10.3196)).unwrap();
    assert!((150.0..350.0).contains(&value), "{value}");
}

/// Needs the network and writes about 0.3 GB to `/tmp/glisr-o2c/dem/`: the step on the coverage
/// of Germany and the Czech Republic, then 3 points against the Elevation API.
#[test]
#[ignore = "downloads about 0.3 GB from the bucket of the Copernicus DEM"]
fn live_run_of_the_step_and_a_check_against_the_api() {
    let runtime = crate::runtime().unwrap();
    let client = download::client().unwrap();
    let directory = Path::new("/tmp/glisr-o2c");
    std::fs::create_dir_all(directory).unwrap();
    let file = directory.join("osm.sqlite3.new");
    if file.exists() {
        std::fs::remove_file(&file).unwrap();
    }
    let connection = schema::create(&file).unwrap();
    for region in ["germany", "czech-republic"] {
        let url = format!("{}/{region}.poly", download::GEOFABRIK);
        let text = runtime
            .block_on(async { client.get(url).send().await?.text().await })
            .unwrap();
        schema::insert_coverage(
            &connection,
            region,
            super::super::poly::read(&text).unwrap(),
        )
        .unwrap();
    }
    let tools = Tools {
        osmium: osmium::fake,
        geofabrik: "",
        bfn: "",
        dem: BASE_URL,
    };
    let context = Environment {
        connection: &connection,
        directory,
        runtime: &runtime,
        client: &client,
        tools: &tools,
    };
    let started = std::time::Instant::now();
    let line = download(&context).unwrap();
    println!("dem: {line} ({:.1} s)", started.elapsed().as_secs_f64());
    let points = [(50.9747, 10.3196), (47.4212, 10.9847), (50.0755, 14.4378)];
    let coordinates: Vec<Coordinate> = points
        .map(|(latitude, longitude)| at(latitude, longitude))
        .to_vec();
    let mut tiles = Tiles::new(&directory.join(DIRECTORY));
    let api = runtime.block_on(crate::tracks::elevation::elevations(
        &client,
        crate::tracks::elevation::BASE_URL,
        &coordinates,
        &[],
        None,
    ));
    for (index, point) in coordinates.iter().enumerate() {
        println!(
            "point {point:?}: dem {:?}, api {:?}",
            tiles.elevation(*point),
            api.0[index]
        );
    }
    println!("api failure: {:?}", api.1);
}
