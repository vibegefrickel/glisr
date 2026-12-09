//! The queries of the offline file over the invented export of the fixtures.

use geo::Coord;

use super::*;
use crate::offline::testing;

/// An offline file with the records of the export and the coverage of the polygon, and the
/// statements of `more`.
fn write(dir: &tempfile::TempDir, more: &str) -> std::path::PathBuf {
    let path = dir.path().join("osm.sqlite3");
    let built = testing::write(&path, more);
    assert_eq!(built, "6 POIs, 2 areas, 4 places from 16 features");
    path
}

/// The open file of `write`.
fn offline_with(dir: &tempfile::TempDir, more: &str) -> Offline {
    Offline::open(&write(dir, more)).unwrap().unwrap()
}

fn offline(dir: &tempfile::TempDir) -> Offline {
    offline_with(dir, "")
}

fn rect(west: f64, south: f64, east: f64, north: f64) -> Rect<f64> {
    Rect::new(Coord { x: west, y: south }, Coord { x: east, y: north })
}

fn at(latitude: f64, longitude: f64) -> Coordinate {
    Coordinate {
        latitude,
        longitude,
    }
}

fn names(places: &[Place]) -> Vec<&str> {
    places.iter().map(|place| place.name.as_str()).collect()
}

#[test]
fn a_missing_file_is_none_and_another_version_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    assert!(
        Offline::open(&dir.path().join("osm.sqlite3"))
            .unwrap()
            .is_none()
    );
    let path = write(
        &dir,
        "UPDATE meta SET value = '0' WHERE key = 'schema_version'",
    );
    let error = Offline::open(&path).unwrap_err();
    assert!(
        error
            .to_string()
            .ends_with("has another version. Run `glisr data update`"),
        "{error}"
    );
}

#[test]
fn the_pois_inside_overlapping_boxes_come_once_with_their_facts() {
    let dir = tempfile::tempdir().unwrap();
    let offline = offline(&dir);
    let boxes = [
        rect(10.19, 50.19, 10.22, 50.22),
        rect(10.2, 50.2, 10.35, 50.35),
    ];
    let pois = offline.pois(&boxes).unwrap();
    let found: Vec<_> = pois.iter().map(|poi| poi.osm_id.as_str()).collect();
    assert_eq!(found, ["node/101", "node/102", "way/201"]);
    assert_eq!(pois[0].category, PoiCategory::DrinkingWater);
    assert_eq!(pois[0].at, at(50.2, 10.2));
    assert_eq!(pois[0].tags.get("fee").map(String::as_str), Some("no"));
    assert_eq!(pois[1].opening_hours.as_deref(), Some("Mo-Sa 06:00-18:00"));
    assert_eq!(pois[2].name.as_deref(), Some("Example Market"));
    assert_eq!(offline.pois(&[rect(0.0, 0.0, 1.0, 1.0)]).unwrap(), []);
    assert_eq!(offline.pois(&[]).unwrap(), []);
}

#[test]
fn a_poi_of_a_category_that_glisr_dropped_stays_out() {
    let dir = tempfile::tempdir().unwrap();
    let offline = offline_with(
        &dir,
        "UPDATE pois SET category = 'gone' WHERE osm_id = 'node/101'",
    );
    let pois = offline.pois(&[rect(10.0, 50.0, 11.0, 51.0)]).unwrap();
    assert_eq!(pois.len(), 5);
    assert!(pois.iter().all(|poi| poi.osm_id != "node/101"));
}

#[test]
fn the_areas_whose_box_touches_a_box_come_with_their_shape() {
    let dir = tempfile::tempdir().unwrap();
    let offline = offline_with(
        &dir,
        "INSERT INTO areas (source, class, name, area_id, shape) VALUES ('bfn', 'gone', 'x', 'x', '');
         INSERT INTO areas_index VALUES (last_insert_rowid(), 10.0, 11.0, 50.0, 51.0);",
    );
    let moor = rect(10.29, 50.29, 10.5, 50.5);
    let areas = offline.areas(moor, AreaSource::Osm).unwrap();
    assert_eq!(areas.len(), 1);
    assert_eq!(areas[0].source, AreaSource::Osm);
    assert_eq!(areas[0].class, AreaClass::NatureReserve);
    assert_eq!(areas[0].name, "Example Moor");
    assert_eq!(areas[0].id, "relation/301");
    assert!(areas[0].shape.contains(&Point::new(10.2, 50.2)));
    // The BfN row in the same box has an empty shape: the filter by source never parses it.
    assert!(offline.areas(moor, AreaSource::Bfn).unwrap().is_empty());
    let park = offline
        .areas(rect(20.0, 47.0, 20.6, 47.2), AreaSource::Osm)
        .unwrap();
    assert_eq!(park[0].class, AreaClass::NationalPark);
    assert!(
        offline
            .areas(rect(0.0, 0.0, 1.0, 1.0), AreaSource::Osm)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn the_places_near_a_point_come_nearest_first_within_the_radius() {
    let dir = tempfile::tempdir().unwrap();
    let offline = offline(&dir);
    let near = offline.places_near(at(50.51, 10.54), 10_000.0).unwrap();
    assert_eq!(names(&near), ["Example Village", "Exampleton"]);
    assert_eq!(near[0].kind, "village");
    assert_eq!(near[0].population, 800);
    assert!(
        offline
            .places_near(at(10.0, 10.0), 10_000.0)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn the_places_of_a_name_start_come_largest_first_up_to_the_limit() {
    let dir = tempfile::tempdir().unwrap();
    let offline = offline(&dir);
    let found = offline.places_named("ex", 10).unwrap();
    assert_eq!(names(&found), ["Exampleton", "Example Village", "Exhamlet"]);
    assert_eq!(
        names(&offline.places_named("EX", 1).unwrap()),
        ["Exampleton"]
    );
    assert_eq!(
        names(&offline.places_named("Other_", 10).unwrap()),
        ["Other_City"]
    );
    assert!(
        offline
            .places_named("Example_Village", 10)
            .unwrap()
            .is_empty()
    );
    assert!(offline.places_named("%", 10).unwrap().is_empty());
}

#[test]
fn the_coverage_holds_the_regions_without_their_holes() {
    let dir = tempfile::tempdir().unwrap();
    let offline = offline(&dir);
    assert!(offline.covers(at(50.2, 10.2)));
    assert!(offline.covers(at(47.5, 21.0)));
    assert!(!offline.covers(at(50.55, 10.7)), "the hole");
    assert!(!offline.covers(at(0.0, 0.0)));
    assert_eq!(offline.regions().collect::<Vec<_>>(), ["example"]);
}

#[test]
fn the_status_reads_the_meta_rows_and_the_counts() {
    let dir = tempfile::tempdir().unwrap();
    let offline = offline_with(
        &dir,
        "INSERT INTO meta VALUES ('source.osm.example', '2026-12-08T00:13:57Z')",
    );
    assert_eq!(
        offline.meta().unwrap(),
        [
            ("schema_version".to_owned(), "1".to_owned()),
            (
                "source.osm.example".to_owned(),
                "2026-12-08T00:13:57Z".to_owned()
            )
        ]
    );
    assert_eq!(
        offline.counts().unwrap(),
        Counts {
            pois: 6,
            areas: 2,
            places: 4
        }
    );
}

#[test]
fn a_closed_way_as_a_line_and_as_an_area_gives_one_poi() {
    let dir = tempfile::tempdir().unwrap();
    let offline = offline(&dir);
    let rows: i64 = offline
        .connection
        .query_row(
            "SELECT COUNT(*) FROM pois WHERE osm_id = 'way/203'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(rows, 1);
    let pois = offline.pois(&[rect(10.79, 50.79, 10.82, 50.82)]).unwrap();
    assert_eq!(pois.len(), 1);
    assert_eq!(pois[0].name.as_deref(), Some("Example Cafe"));
}

#[test]
fn an_area_along_several_boxes_comes_once_and_is_parsed_once() {
    let dir = tempfile::tempdir().unwrap();
    // A second row of the moor with a broken shape: a parse of it is an error.
    let offline = offline_with(
        &dir,
        "INSERT INTO areas (source, class, name, area_id, shape)
             VALUES ('osm', 'nature_reserve', 'Example Moor', 'relation/301', 'broken');
         INSERT INTO areas_index VALUES (last_insert_rowid(), 10.0, 11.0, 50.0, 51.0);",
    );
    let boxes = [rect(10.29, 50.29, 10.4, 50.4), rect(10.3, 50.3, 10.5, 50.5)];
    let areas = offline.areas_once(&boxes, AreaSource::Osm).unwrap();
    let found: Vec<_> = areas.iter().map(|area| area.id.as_str()).collect();
    assert_eq!(found, ["relation/301"]);
    assert!(areas[0].shape.contains(&Point::new(10.2, 50.2)));
    // The plain read of one box parses every row, so the broken row is an error there.
    offline.areas(boxes[0], AreaSource::Osm).unwrap_err();
    assert_eq!(offline.areas_once(&[], AreaSource::Osm).unwrap(), []);
}

#[test]
fn two_areas_without_an_id_both_come_once_along_several_boxes() {
    let dir = tempfile::tempdir().unwrap();
    let square = r#"{"type":"MultiPolygon","coordinates":[[[[10.3,50.3],[10.4,50.3],[10.4,50.4],[10.3,50.3]]]]}"#;
    let offline = offline_with(
        &dir,
        &format!(
            "INSERT INTO areas (source, class, name, area_id, shape)
                 VALUES ('bfn', 'naturschutzgebiet', 'Example North', '', '{square}');
             INSERT INTO areas_index VALUES (last_insert_rowid(), 10.3, 10.4, 50.3, 50.4);
             INSERT INTO areas (source, class, name, area_id, shape)
                 VALUES ('bfn', 'naturschutzgebiet', 'Example South', '', '{square}');
             INSERT INTO areas_index VALUES (last_insert_rowid(), 10.3, 10.4, 50.3, 50.4);"
        ),
    );
    let boxes = [rect(10.29, 50.29, 10.4, 50.4), rect(10.3, 50.3, 10.5, 50.5)];
    let areas = offline.areas_once(&boxes, AreaSource::Bfn).unwrap();
    let names: Vec<_> = areas.iter().map(|area| area.name.as_str()).collect();
    assert_eq!(names, ["Example North", "Example South"]);
}
