//! The POIs: the replace of one track, the load with the adventures, the cascade of a new
//! import.

use super::{Bench, adventures::draft};
use crate::model::{AdventureId, AdventureTarget, Coordinate, Poi, PoiCategory, TrackKind};

fn poi(osm_id: &str, at_m: u32, opening_hours: Option<&str>) -> Poi {
    Poi {
        osm_id: osm_id.to_owned(),
        category: PoiCategory::Bakery,
        name: Some("Invented Bakery".to_owned()),
        at: Coordinate {
            latitude: 50.9,
            longitude: 10.3,
        },
        at_m,
        off_m: 120,
        opening_hours: opening_hours.map(str::to_owned),
        tags: std::collections::BTreeMap::new(),
    }
}

fn with_track(bench: &Bench) -> AdventureId {
    bench
        .store
        .save_track(
            &AdventureTarget::New("Ridge".to_owned()),
            &draft(TrackKind::Planned, 9000),
        )
        .unwrap()
}

fn pois_of(bench: &Bench, id: AdventureId) -> Vec<Poi> {
    let adventures = bench.store.adventures().unwrap();
    let adventure = adventures
        .iter()
        .find(|adventure| adventure.id == id)
        .unwrap();
    adventure.track(TrackKind::Planned).unwrap().pois.clone()
}

#[test]
fn a_fetch_replaces_the_pois_of_its_track_and_they_load_by_their_metre() {
    let bench = Bench::new();
    let id = with_track(&bench);
    assert!(pois_of(&bench, id).is_empty());
    let later = poi("node/2", 5000, Some("Mo-Sa 07:00-18:00"));
    let first = Poi {
        name: None,
        category: PoiCategory::WaterTap,
        ..poi("way/1", 1200, None)
    };
    // The store keeps a bakery without a name, and the load leaves it out (`facts::shows`).
    let hidden = Poi {
        name: None,
        ..poi("node/3", 3000, None)
    };
    bench
        .store
        .replace_pois(
            id,
            TrackKind::Planned,
            &bench.store.stamp(id, TrackKind::Planned),
            &[later.clone(), first.clone(), hidden],
        )
        .unwrap();
    assert_eq!(pois_of(&bench, id), [first, later.clone()]);
    assert_eq!(bench.count("pois"), 3);
    bench
        .store
        .replace_pois(
            id,
            TrackKind::Planned,
            &bench.store.stamp(id, TrackKind::Planned),
            std::slice::from_ref(&later),
        )
        .unwrap();
    assert_eq!(pois_of(&bench, id), [later]);
    assert_eq!(bench.count("pois"), 1);
}

#[test]
fn a_track_that_is_gone_keeps_no_pois() {
    let bench = Bench::new();
    let id = with_track(&bench);
    bench
        .store
        .replace_pois(
            id,
            TrackKind::Tracked,
            &bench.store.stamp(id, TrackKind::Planned),
            &[poi("node/1", 0, None)],
        )
        .unwrap();
    assert_eq!(bench.count("pois"), 0);
}

#[test]
fn a_track_that_an_import_replaced_during_the_fetch_keeps_no_pois() {
    let bench = Bench::new();
    let id = with_track(&bench);
    let stamp = bench.store.stamp(id, TrackKind::Planned);
    bench
        .store
        .save_track(
            &AdventureTarget::Existing(id),
            &draft(TrackKind::Planned, 9100),
        )
        .unwrap();
    bench
        .store
        .replace_pois(id, TrackKind::Planned, &stamp, &[poi("node/1", 0, None)])
        .unwrap();
    assert_eq!(bench.count("pois"), 0);
}

#[test]
fn a_new_import_drops_the_pois_and_an_unknown_category_drops_on_the_load() {
    let bench = Bench::new();
    let id = with_track(&bench);
    bench
        .store
        .replace_pois(
            id,
            TrackKind::Planned,
            &bench.store.stamp(id, TrackKind::Planned),
            &[poi("node/1", 0, None), poi("node/2", 10, None)],
        )
        .unwrap();
    rusqlite::Connection::open(&bench.path)
        .unwrap()
        .execute(
            "UPDATE pois SET category = 'pub' WHERE osm_id = 'node/1'",
            [],
        )
        .unwrap();
    assert_eq!(pois_of(&bench, id), [poi("node/2", 10, None)]);
    bench
        .store
        .save_track(
            &AdventureTarget::Existing(id),
            &draft(TrackKind::Planned, 9100),
        )
        .unwrap();
    assert_eq!(bench.count("pois"), 0);
}

#[test]
fn a_row_with_an_old_key_loads_next_to_a_new_category() {
    let bench = Bench::new();
    let id = with_track(&bench);
    let tree = Poi {
        category: PoiCategory::OldTree,
        ..poi("node/2", 10, None)
    };
    bench
        .store
        .replace_pois(
            id,
            TrackKind::Planned,
            &bench.store.stamp(id, TrackKind::Planned),
            &[poi("node/1", 0, None), tree.clone()],
        )
        .unwrap();
    // A row that an older glisr wrote with the key of the first version.
    rusqlite::Connection::open(&bench.path)
        .unwrap()
        .execute(
            "UPDATE pois SET category = 'water_tap' WHERE osm_id = 'node/1'",
            [],
        )
        .unwrap();
    let tap = Poi {
        category: PoiCategory::WaterTap,
        ..poi("node/1", 0, None)
    };
    assert_eq!(pois_of(&bench, id), [tap, tree]);
}

#[test]
fn the_tags_of_a_poi_load_again_and_a_row_without_tags_has_none() {
    let bench = Bench::new();
    let id = with_track(&bench);
    let spring = Poi {
        tags: [("drinking_water", "yes"), ("seasonal", "yes")]
            .into_iter()
            .map(|(key, value)| (key.to_owned(), value.to_owned()))
            .collect(),
        ..poi("node/3", 2000, None)
    };
    let stamp = bench.store.stamp(id, TrackKind::Planned);
    let pois = [spring.clone(), poi("node/4", 3000, None)];
    bench
        .store
        .replace_pois(id, TrackKind::Planned, &stamp, &pois)
        .unwrap();
    assert_eq!(pois_of(&bench, id)[0], spring);
    // A row of an older fetch and a broken text both read as no tags.
    rusqlite::Connection::open(&bench.path)
        .unwrap()
        .execute_batch(
            "UPDATE pois SET tags = NULL WHERE osm_id = 'node/3';
             UPDATE pois SET tags = 'not json' WHERE osm_id = 'node/4';",
        )
        .unwrap();
    assert!(pois_of(&bench, id).iter().all(|poi| poi.tags.is_empty()));
}

#[test]
fn a_complete_fetch_with_no_pois_marks_its_track_and_a_new_import_drops_the_mark() {
    let bench = Bench::new();
    let id = with_track(&bench);
    assert!(!bench.store.pois_fetched(id, TrackKind::Planned).unwrap());
    bench
        .store
        .replace_pois(
            id,
            TrackKind::Planned,
            &bench.store.stamp(id, TrackKind::Planned),
            &[],
        )
        .unwrap();
    assert!(bench.store.pois_fetched(id, TrackKind::Planned).unwrap());
    assert!(!bench.store.pois_fetched(id, TrackKind::Tracked).unwrap());
    bench
        .store
        .save_track(
            &AdventureTarget::Existing(id),
            &draft(TrackKind::Planned, 9100),
        )
        .unwrap();
    assert!(!bench.store.pois_fetched(id, TrackKind::Planned).unwrap());
}

/// A partial fetch keeps its POIs but drops the mark of an older complete fetch, so `r` and the
/// next start ask again.
#[test]
fn a_partial_fetch_keeps_its_pois_and_drops_the_mark() {
    let bench = Bench::new();
    let id = with_track(&bench);
    let stamp = bench.store.stamp(id, TrackKind::Planned);
    bench
        .store
        .replace_pois(id, TrackKind::Planned, &stamp, &[])
        .unwrap();
    assert!(bench.store.pois_fetched(id, TrackKind::Planned).unwrap());
    bench
        .store
        .replace_partial_pois(id, TrackKind::Planned, &stamp, &[poi("node/1", 0, None)])
        .unwrap();
    assert!(!bench.store.pois_fetched(id, TrackKind::Planned).unwrap());
    assert_eq!(pois_of(&bench, id).len(), 1);
}

#[test]
fn a_version_18_file_marks_each_track_with_pois() {
    let bench = Bench::new();
    let id = with_track(&bench);
    let empty = bench
        .store
        .save_track(
            &AdventureTarget::New("Lake".to_owned()),
            &draft(TrackKind::Planned, 4000),
        )
        .unwrap();
    bench
        .store
        .replace_pois(
            id,
            TrackKind::Planned,
            &bench.store.stamp(id, TrackKind::Planned),
            &[poi("node/1", 0, None)],
        )
        .unwrap();
    rusqlite::Connection::open(&bench.path)
        .unwrap()
        .execute_batch(&format!("{} PRAGMA user_version=18;", super::UNDO_V19))
        .unwrap();
    let store = crate::store::Store::open(&bench.path).unwrap();
    assert!(store.pois_fetched(id, TrackKind::Planned).unwrap());
    assert!(!store.pois_fetched(empty, TrackKind::Planned).unwrap());
}

#[test]
fn a_clear_removes_the_pois_and_the_mark_of_one_track() {
    let bench = Bench::new();
    let id = with_track(&bench);
    let stamp = bench.store.stamp(id, TrackKind::Planned);
    bench
        .store
        .replace_pois(id, TrackKind::Planned, &stamp, &[poi("node/1", 0, None)])
        .unwrap();
    bench.store.clear_pois(id, TrackKind::Tracked).unwrap();
    assert_eq!(pois_of(&bench, id).len(), 1, "another kind keeps its POIs");
    bench.store.clear_pois(id, TrackKind::Planned).unwrap();
    assert!(pois_of(&bench, id).is_empty());
    assert!(!bench.store.pois_fetched(id, TrackKind::Planned).unwrap());
}

#[test]
fn one_adventure_loads_as_in_the_list_with_only_its_own_pois() {
    let bench = Bench::new();
    let ridge = with_track(&bench);
    let valley = bench
        .store
        .save_track(
            &AdventureTarget::New("Valley".to_owned()),
            &draft(TrackKind::Planned, 7000),
        )
        .unwrap();
    for (id, osm_id) in [(ridge, "node/1"), (valley, "node/2")] {
        bench
            .store
            .replace_pois(
                id,
                TrackKind::Planned,
                &bench.store.stamp(id, TrackKind::Planned),
                &[poi(osm_id, 100, None)],
            )
            .unwrap();
    }
    let all = bench.store.adventures().unwrap();
    for id in [ridge, valley] {
        let one = bench.store.adventure(id).unwrap().unwrap();
        assert_eq!(Some(&one), all.iter().find(|adventure| adventure.id == id));
    }
    assert_eq!(pois_of(&bench, valley)[0].osm_id, "node/2");
    let gone = AdventureId(valley.0 + 1);
    assert_eq!(bench.store.adventure(gone).unwrap(), None);
}
