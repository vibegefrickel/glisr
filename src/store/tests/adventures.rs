//! The adventures and their tracks: the load of the notes, the links, the packing list and the
//! map layer.

use super::Bench;
use crate::model::{
    AdventureId, AdventureTarget, Coordinate, ListId, MapLayer, Stats, TrackDraft, TrackKind,
    TrackSource,
};

pub(super) fn stats(distance_m: u32) -> Stats {
    let at = |latitude| Coordinate {
        latitude,
        longitude: 10.3,
    };
    Stats {
        distance_m,
        ascent_m: 120,
        descent_m: 80,
        lowest_m: Some(300),
        highest_m: Some(350),
        total_s: None,
        moving_s: None,
        start: at(50.9),
        end: at(50.92),
        south_west: at(50.9),
        north_east: at(50.92),
    }
}

pub(super) fn draft(kind: TrackKind, distance_m: u32) -> TrackDraft {
    TrackDraft {
        kind,
        source: TrackSource::Brouter,
        file_names: vec![format!("{}.gpx", kind.key())],
        gpx: format!("<gpx>{distance_m}</gpx>").into_bytes(),
        stats: stats(distance_m),
        days: Vec::new(),
        region: Some("Example Village".to_owned()),
        link: None,
    }
}

pub(super) fn new(name: &str) -> AdventureTarget {
    AdventureTarget::New(name.to_owned())
}

#[test]
fn a_removed_list_leaves_the_adventure() {
    let bench = Bench::new();
    let (list, _category, _rows) = bench.filled_category("Weekend", 1);
    let id = bench
        .store
        .save_track(&new("Ridge"), &draft(TrackKind::Planned, 5000))
        .unwrap();
    bench.store.set_packing_list(id, Some(list)).unwrap();
    assert_eq!(bench.store.adventures().unwrap()[0].list_id, Some(list));
    bench.store.remove_list(list).unwrap();
    let adventures = bench.store.adventures().unwrap();
    assert_eq!(adventures.len(), 1);
    assert_eq!(adventures[0].list_id, None);
}

#[test]
fn p_links_a_packing_list_to_several_adventures_and_removes_one_link() {
    let bench = Bench::new();
    let (list, _category, _rows) = bench.filled_category("Weekend", 1);
    let ridge = bench
        .store
        .save_track(&new("Ridge"), &draft(TrackKind::Planned, 5000))
        .unwrap();
    let valley = bench
        .store
        .save_track(&new("Valley"), &draft(TrackKind::Planned, 3000))
        .unwrap();
    assert_eq!(bench.store.adventures().unwrap()[0].list_id, None);
    bench.store.set_packing_list(ridge, Some(list)).unwrap();
    bench.store.set_packing_list(valley, Some(list)).unwrap();
    let linked = |bench: &Bench| -> Vec<Option<ListId>> {
        let adventures = bench.store.adventures().unwrap();
        adventures
            .iter()
            .map(|adventure| adventure.list_id)
            .collect()
    };
    assert_eq!(linked(&bench), [Some(list), Some(list)]);
    bench.store.set_packing_list(ridge, None).unwrap();
    assert_eq!(linked(&bench), [None, Some(list)]);
    let error = bench
        .store
        .set_packing_list(AdventureId(valley.0 + 1), Some(list))
        .unwrap_err();
    assert!(error.to_string().contains("does not exist"), "{error}");
    // An unknown list breaks the foreign key and changes nothing.
    assert!(
        bench
            .store
            .set_packing_list(ridge, Some(ListId(list.0 + 99)))
            .is_err()
    );
    assert_eq!(linked(&bench), [None, Some(list)]);
}

#[test]
fn the_notes_and_the_links_load_in_their_order() {
    let bench = Bench::new();
    let id = bench
        .store
        .save_track(&new("Ridge"), &draft(TrackKind::Planned, 5000))
        .unwrap();
    rusqlite::Connection::open(&bench.path)
        .unwrap()
        .execute_batch(&format!(
            "UPDATE adventures SET notes = 'Water at km 12', post_notes = 'Rain on day 2'
                 WHERE id = {id};
             INSERT INTO adventure_links (adventure_id, label, url, position)
                 VALUES ({id}, 'Tour', 'https://example.org/tour', 1),
                        ({id}, '', 'https://example.org/hut', 0);",
            id = id.0
        ))
        .unwrap();
    let adventure = &bench.store.adventures().unwrap()[0];
    assert_eq!(adventure.notes, "Water at km 12");
    assert_eq!(adventure.post_notes, "Rain on day 2");
    let urls: Vec<_> = adventure
        .links
        .iter()
        .map(|link| link.url.as_str())
        .collect();
    assert_eq!(
        urls,
        ["https://example.org/hut", "https://example.org/tour"]
    );
}

#[test]
fn gm_stores_the_map_layer_and_a_new_adventure_starts_on_osm_standard() {
    let bench = Bench::new();
    let id = bench
        .store
        .save_track(&new("Ridge"), &draft(TrackKind::Planned, 5000))
        .unwrap();
    assert_eq!(
        bench.store.adventures().unwrap()[0].map_layer,
        MapLayer::OsmStandard
    );
    let stored: String = rusqlite::Connection::open(&bench.path)
        .unwrap()
        .query_row("SELECT map_layer FROM adventures", [], |row| row.get(0))
        .unwrap();
    assert_eq!(stored, "osm");
    bench.store.set_map_layer(id, MapLayer::CyclOsm).unwrap();
    assert_eq!(
        bench.store.adventures().unwrap()[0].map_layer,
        MapLayer::CyclOsm
    );
    let error = bench
        .store
        .set_map_layer(AdventureId(id.0 + 1), MapLayer::CyclOsm)
        .unwrap_err();
    assert!(error.to_string().contains("does not exist"), "{error}");
}

#[test]
fn an_adventure_on_the_retired_opentopomap_reads_as_osm_standard() {
    let bench = Bench::new();
    let id = bench
        .store
        .save_track(&new("Ridge"), &draft(TrackKind::Planned, 5000))
        .unwrap();
    rusqlite::Connection::open(&bench.path)
        .unwrap()
        .execute(
            "UPDATE adventures SET map_layer = 'opentopomap' WHERE id = ?1",
            [id.0],
        )
        .unwrap();
    assert_eq!(
        bench.store.adventures().unwrap()[0].map_layer,
        MapLayer::OsmStandard
    );
}

#[test]
fn an_unknown_map_layer_in_the_file_reads_as_osm_standard() {
    let bench = Bench::new();
    let id = bench
        .store
        .save_track(&new("Ridge"), &draft(TrackKind::Planned, 5000))
        .unwrap();
    rusqlite::Connection::open(&bench.path)
        .unwrap()
        .execute(
            "UPDATE adventures SET map_layer = 'satellite' WHERE id = ?1",
            [id.0],
        )
        .unwrap();
    let adventures = bench.store.adventures().unwrap();
    assert_eq!(adventures[0].map_layer, MapLayer::OsmStandard);
    assert_eq!(adventures[0].name, "Ridge");
}

#[test]
fn an_unknown_status_in_the_file_is_an_error_that_names_it() {
    let bench = Bench::new();
    let id = bench
        .store
        .save_track(&new("Ridge"), &draft(TrackKind::Planned, 5000))
        .unwrap();
    let connection = rusqlite::Connection::open(&bench.path).unwrap();
    connection
        .execute_batch("PRAGMA ignore_check_constraints = ON;")
        .unwrap();
    connection
        .execute(
            "UPDATE adventures SET status = 'lost' WHERE id = ?1",
            [id.0],
        )
        .unwrap();
    let error = bench.store.adventures().unwrap_err();
    assert_eq!(
        error.to_string(),
        format!("the adventure {} has the status lost", id.0)
    );
}

#[test]
fn a_date_that_is_not_iso_in_the_file_is_an_error_that_names_it() {
    let bench = Bench::new();
    let id = bench
        .store
        .save_track(&new("Ridge"), &draft(TrackKind::Planned, 5000))
        .unwrap();
    rusqlite::Connection::open(&bench.path)
        .unwrap()
        .execute(
            "UPDATE adventures SET start_date = 'next summer' WHERE id = ?1",
            [id.0],
        )
        .unwrap();
    let error = bench.store.adventures().unwrap_err();
    assert_eq!(error.to_string(), "the store holds the date next summer");
}
