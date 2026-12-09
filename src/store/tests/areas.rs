//! The sections of the protected areas: the replace of one source of one track, the marks of the
//! sources, the load with the adventures, the cascade of a new import, and the migration of the
//! marks.

use super::{Bench, adventures::draft};
use crate::model::{
    AdventureId, AdventureTarget, AreaClass, AreaMark, AreaSection, AreaSource, AreaWrite,
    TrackKind,
};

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

/// The complete BfN write of `sections`.
fn bfn(sections: &[AreaSection]) -> [AreaWrite; 1] {
    [AreaWrite {
        source: AreaSource::Bfn,
        sections: sections.to_vec(),
        mark: AreaMark::Set,
    }]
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

/// The marked sources of the track of `kind` of the adventure `id`, as the adventures load
/// them.
fn marks_of(store: &crate::store::Store, id: AdventureId, kind: TrackKind) -> Vec<AreaSource> {
    let adventures = store.adventures().unwrap();
    let adventure = adventures
        .iter()
        .find(|adventure| adventure.id == id)
        .unwrap();
    adventure
        .track(kind)
        .map_or_else(Vec::new, |track| track.area_marks.clone())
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
        .replace_areas(
            id,
            TrackKind::Planned,
            &bench.store.stamp(id, TrackKind::Planned),
            &bfn(&[later.clone(), first.clone()]),
        )
        .unwrap();
    assert_eq!(
        areas_of(&bench, id, TrackKind::Planned),
        [first, later.clone()]
    );
    bench
        .store
        .replace_areas(
            id,
            TrackKind::Planned,
            &bench.store.stamp(id, TrackKind::Planned),
            &bfn(std::slice::from_ref(&later)),
        )
        .unwrap();
    assert_eq!(areas_of(&bench, id, TrackKind::Planned), [later]);
    assert_eq!(bench.count("areas"), 1);
}

#[test]
fn a_track_that_is_gone_keeps_no_sections() {
    let bench = Bench::new();
    let id = with_track(&bench);
    bench
        .store
        .replace_areas(
            id,
            TrackKind::Tracked,
            &bench.store.stamp(id, TrackKind::Planned),
            &bfn(&[section("Invented Moor", 0, 10)]),
        )
        .unwrap();
    assert_eq!(bench.count("areas"), 0);
}

#[test]
fn a_track_that_an_import_replaced_during_the_fetch_keeps_no_sections() {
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
        .replace_areas(
            id,
            TrackKind::Planned,
            &stamp,
            &bfn(&[section("Invented Moor", 0, 10)]),
        )
        .unwrap();
    assert_eq!(bench.count("areas"), 0);
    assert!(marks_of(&bench.store, id, TrackKind::Planned).is_empty());
}

#[test]
fn a_new_import_of_the_track_drops_its_sections() {
    let bench = Bench::new();
    let id = with_track(&bench);
    bench
        .store
        .replace_areas(
            id,
            TrackKind::Planned,
            &bench.store.stamp(id, TrackKind::Planned),
            &bfn(&[section("Invented Moor", 0, 10)]),
        )
        .unwrap();
    assert_eq!(bench.count("areas"), 1);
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
fn the_version_17_migration_keeps_only_the_national_parks_and_the_nature_reserves() {
    let bench = Bench::new();
    let id = with_track(&bench);
    bench
        .store
        .replace_areas(
            id,
            TrackKind::Planned,
            &bench.store.stamp(id, TrackKind::Planned),
            &bfn(&[section("Moor", 100, 900), section("Heath", 1000, 1200)]),
        )
        .unwrap();
    rusqlite::Connection::open(&bench.path)
        .unwrap()
        .execute_batch(&format!(
            "{} UPDATE areas SET class = 'ffh' WHERE name = 'Heath'; PRAGMA user_version=16;",
            super::UNDO_V18
        ))
        .unwrap();
    let store = crate::store::Store::open(&bench.path).unwrap();
    let adventures = store.adventures().unwrap();
    let areas = &adventures[0].track(TrackKind::Planned).unwrap().areas;
    assert_eq!(areas.as_slice(), [section("Moor", 100, 900)]);
}

#[test]
fn a_version_9_file_keeps_its_sections_with_an_empty_area_id() {
    let bench = Bench::new();
    let id = with_track(&bench);
    bench
        .store
        .replace_areas(
            id,
            TrackKind::Planned,
            &bench.store.stamp(id, TrackKind::Planned),
            &bfn(&[section("Moor", 100, 900)]),
        )
        .unwrap();
    rusqlite::Connection::open(&bench.path)
        .unwrap()
        .execute_batch(&format!("{} DROP TABLE area_fetches; ALTER TABLE areas DROP COLUMN area_id; ALTER TABLE rows DROP COLUMN packed; ALTER TABLE lists DROP COLUMN template; PRAGMA user_version=9;", super::UNDO_V14))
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

#[test]
fn a_write_replaces_only_its_source_and_sets_only_its_mark() {
    let bench = Bench::new();
    let id = with_track(&bench);
    assert!(marks_of(&bench.store, id, TrackKind::Planned).is_empty());
    let moor = section("Invented Moor", 0, 10);
    let marsh = AreaSection {
        source: AreaSource::Osm,
        class: AreaClass::NatureReserve,
        ..section("Invented Marsh", 20, 30)
    };
    bench
        .store
        .replace_areas(
            id,
            TrackKind::Planned,
            &bench.store.stamp(id, TrackKind::Planned),
            &bfn(std::slice::from_ref(&moor)),
        )
        .unwrap();
    let osm = AreaWrite {
        source: AreaSource::Osm,
        sections: vec![marsh.clone()],
        mark: AreaMark::Drop,
    };
    bench
        .store
        .replace_areas(
            id,
            TrackKind::Planned,
            &bench.store.stamp(id, TrackKind::Planned),
            std::slice::from_ref(&osm),
        )
        .unwrap();
    assert_eq!(
        areas_of(&bench, id, TrackKind::Planned),
        [moor, marsh.clone()]
    );
    assert_eq!(
        marks_of(&bench.store, id, TrackKind::Planned),
        [AreaSource::Bfn]
    );
    // A second complete BfN write replaces the BfN rows and keeps the OSM rows.
    bench
        .store
        .replace_areas(
            id,
            TrackKind::Planned,
            &bench.store.stamp(id, TrackKind::Planned),
            &bfn(&[]),
        )
        .unwrap();
    bench
        .store
        .replace_areas(
            id,
            TrackKind::Planned,
            &bench.store.stamp(id, TrackKind::Planned),
            &[AreaWrite {
                mark: AreaMark::Set,
                ..osm
            }],
        )
        .unwrap();
    assert_eq!(areas_of(&bench, id, TrackKind::Planned), [marsh]);
    assert_eq!(
        marks_of(&bench.store, id, TrackKind::Planned),
        AreaSource::ALL
    );
    assert_eq!(bench.count("area_fetches"), 2);
    assert!(marks_of(&bench.store, id, TrackKind::Tracked).is_empty());
}

#[test]
fn a_new_import_of_the_track_drops_its_marks() {
    let bench = Bench::new();
    let id = with_track(&bench);
    bench
        .store
        .replace_areas(
            id,
            TrackKind::Planned,
            &bench.store.stamp(id, TrackKind::Planned),
            &bfn(&[]),
        )
        .unwrap();
    assert_eq!(bench.count("area_fetches"), 1);
    bench
        .store
        .save_track(
            &AdventureTarget::Existing(id),
            &draft(TrackKind::Planned, 9100),
        )
        .unwrap();
    assert_eq!(bench.count("area_fetches"), 0);
    assert!(marks_of(&bench.store, id, TrackKind::Planned).is_empty());
}

#[test]
fn a_version_10_file_marks_both_sources_of_each_track_with_sections() {
    let bench = Bench::new();
    let with_rows = with_track(&bench);
    let without_rows = bench
        .store
        .save_track(
            &AdventureTarget::New("Valley".to_owned()),
            &draft(TrackKind::Planned, 4000),
        )
        .unwrap();
    bench
        .store
        .replace_areas(
            with_rows,
            TrackKind::Planned,
            &bench.store.stamp(with_rows, TrackKind::Planned),
            &bfn(&[
                section("Invented Moor", 0, 10),
                section("Invented Fen", 20, 30),
            ]),
        )
        .unwrap();
    rusqlite::Connection::open(&bench.path)
        .unwrap()
        .execute_batch(&format!("{} DROP TABLE area_fetches; ALTER TABLE rows DROP COLUMN packed; ALTER TABLE lists DROP COLUMN template; PRAGMA user_version=10;", super::UNDO_V14))
        .unwrap();
    let store = crate::store::Store::open(&bench.path).unwrap();
    assert_eq!(
        marks_of(&store, with_rows, TrackKind::Planned),
        AreaSource::ALL
    );
    assert!(marks_of(&store, without_rows, TrackKind::Planned).is_empty());
    assert_eq!(bench.count("area_fetches"), 2);
    assert_eq!(bench.count("areas"), 2);
}

#[test]
fn a_stored_source_that_is_unknown_is_an_error_for_an_area_and_for_a_mark() {
    let bench = Bench::new();
    let id = with_track(&bench);
    bench
        .store
        .replace_areas(
            id,
            TrackKind::Planned,
            &bench.store.stamp(id, TrackKind::Planned),
            &bfn(&[section("Moor", 100, 900)]),
        )
        .unwrap();
    let connection = rusqlite::Connection::open(&bench.path).unwrap();
    connection
        .execute_batch("PRAGMA ignore_check_constraints = ON; UPDATE areas SET source = 'moon';")
        .unwrap();
    let error = bench.store.adventures().unwrap_err();
    assert!(
        format!("{error:#}").contains("an area has the source moon"),
        "{error:#}"
    );
    connection
        .execute_batch("UPDATE areas SET source = 'bfn'; UPDATE area_fetches SET source = 'moon';")
        .unwrap();
    let error = bench.store.adventures().unwrap_err();
    assert!(
        format!("{error:#}").contains("an area mark has the source moon"),
        "{error:#}"
    );
}

#[test]
fn a_partial_fetch_removes_the_old_mark_and_a_source_that_was_not_asked_keeps_its_mark() {
    let bench = Bench::new();
    let id = with_track(&bench);
    let stamp = || bench.store.stamp(id, TrackKind::Planned);
    let osm = |name: &str, from_m, to_m| AreaSection {
        source: AreaSource::Osm,
        ..section(name, from_m, to_m)
    };
    let (same, marsh) = (osm("Moor (OSM)", 120, 880), osm("Marsh", 2000, 2500));
    let complete = AreaSource::ALL.map(|source| AreaWrite {
        source,
        sections: if source == AreaSource::Osm {
            vec![same.clone(), marsh.clone()]
        } else {
            Vec::new()
        },
        mark: AreaMark::Set,
    });
    bench
        .store
        .replace_areas(id, TrackKind::Planned, &stamp(), &complete)
        .unwrap();
    assert_eq!(
        marks_of(&bench.store, id, TrackKind::Planned),
        AreaSource::ALL
    );
    // The BfN answers only in part, and the fetch does not ask OSM, because OSM has its mark.
    let moor = section("Moor", 100, 900);
    let fetched = crate::areas::Fetched {
        web: true,
        bfn: Some(crate::areas::Outcome::Partial {
            sections: vec![moor.clone()],
            note: "The BfN does not answer.".to_owned(),
        }),
        osm: None,
    };
    let writes = fetched.writes(&areas_of(&bench, id, TrackKind::Planned));
    bench
        .store
        .replace_areas(id, TrackKind::Planned, &stamp(), &writes)
        .unwrap();
    assert_eq!(
        marks_of(&bench.store, id, TrackKind::Planned),
        [AreaSource::Osm]
    );
    assert_eq!(areas_of(&bench, id, TrackKind::Planned), [moor, marsh]);
}
