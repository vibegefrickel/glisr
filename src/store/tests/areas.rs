//! The sections of the protected areas: the replace of one track, the load with the adventures,
//! the cascade of a new import.

use super::{Bench, adventures::draft};
use crate::model::{AdventureId, AdventureTarget, AreaClass, AreaSection, AreaSource, TrackKind};

fn section(name: &str, from_m: u32, to_m: u32) -> AreaSection {
    AreaSection {
        source: AreaSource::Bfn,
        class: AreaClass::Naturschutzgebiet,
        name: name.to_owned(),
        area_id: format!("NSG-{name}"),
        from_m,
        to_m,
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

fn areas_of(bench: &Bench, id: AdventureId, kind: TrackKind) -> Vec<AreaSection> {
    let adventures = bench.store.adventures().unwrap();
    let adventure = adventures
        .iter()
        .find(|adventure| adventure.id == id)
        .unwrap();
    adventure.track(kind).unwrap().areas.clone()
}

#[test]
fn a_fetch_replaces_the_sections_of_its_track_and_they_load_in_order() {
    let bench = Bench::new();
    let id = with_track(&bench);
    assert!(areas_of(&bench, id, TrackKind::Planned).is_empty());
    let later = section("Invented Fen", 5000, 6200);
    let first = section("Invented Moor", 1200, 2500);
    bench
        .store
        .replace_areas(id, TrackKind::Planned, &[later.clone(), first.clone()])
        .unwrap();
    assert_eq!(
        areas_of(&bench, id, TrackKind::Planned),
        [first, later.clone()]
    );
    bench
        .store
        .replace_areas(id, TrackKind::Planned, std::slice::from_ref(&later))
        .unwrap();
    assert_eq!(areas_of(&bench, id, TrackKind::Planned), [later]);
    assert_eq!(bench.count("areas"), 1);
}

#[test]
fn a_track_that_is_gone_keeps_no_sections() {
    let bench = Bench::new();
    let id = with_track(&bench);
    let error = bench
        .store
        .replace_areas(id, TrackKind::Tracked, &[section("Invented Moor", 0, 10)])
        .unwrap_err();
    assert!(format!("{error:#}").contains("tracked track"), "{error:#}");
    assert_eq!(bench.count("areas"), 0);
}

#[test]
fn a_new_import_of_the_track_drops_its_sections_and_an_unknown_class_reads_as_an_area() {
    let bench = Bench::new();
    let id = with_track(&bench);
    bench
        .store
        .replace_areas(id, TrackKind::Planned, &[section("Invented Moor", 0, 10)])
        .unwrap();
    rusqlite::Connection::open(&bench.path)
        .unwrap()
        .execute("UPDATE areas SET class = 'wilderness'", [])
        .unwrap();
    assert_eq!(
        areas_of(&bench, id, TrackKind::Planned)[0].class,
        AreaClass::ProtectedArea
    );
    bench
        .store
        .save_track(
            &AdventureTarget::Existing(id),
            &draft(TrackKind::Planned, 9100),
        )
        .unwrap();
    assert_eq!(bench.count("areas"), 0);
}

#[test]
fn a_version_9_file_keeps_its_sections_with_an_empty_area_id() {
    let bench = Bench::new();
    let id = with_track(&bench);
    bench
        .store
        .replace_areas(id, TrackKind::Planned, &[section("Moor", 100, 900)])
        .unwrap();
    rusqlite::Connection::open(&bench.path)
        .unwrap()
        .execute_batch("ALTER TABLE areas DROP COLUMN area_id; PRAGMA user_version=9;")
        .unwrap();
    let store = crate::store::Store::open(&bench.path).unwrap();
    let adventures = store.adventures().unwrap();
    let areas = &adventures[0].track(TrackKind::Planned).unwrap().areas;
    let expected = AreaSection {
        area_id: String::new(),
        ..section("Moor", 100, 900)
    };
    assert_eq!(areas.as_slice(), [expected]);
}
