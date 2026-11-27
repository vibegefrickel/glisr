//! The adventures and their tracks: the save of an import, the replace, the dates, the region,
//! the GPX file and the merge of two adventures.

use jiff::civil::date;

use super::Bench;
use crate::model::{
    AdventureId, AdventureMerge, AdventureTarget, Coordinate, ListId, MapLayer, Stats, Status,
    TrackDraft, TrackKind, TrackSource,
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
        days: None,
        region: Some("Example Village".to_owned()),
        link: None,
    }
}

fn new(name: &str) -> AdventureTarget {
    AdventureTarget::New(name.to_owned())
}

#[test]
fn a_planned_track_makes_a_planned_adventure_with_its_region() {
    let bench = Bench::new();
    let id = bench
        .store
        .save_track(&new("Ridge"), &draft(TrackKind::Planned, 5000))
        .unwrap();
    let adventures = bench.store.adventures().unwrap();
    assert_eq!(adventures.len(), 1);
    let adventure = &adventures[0];
    assert_eq!((adventure.id, adventure.name.as_str()), (id, "Ridge"));
    assert_eq!(adventure.status, Status::Planned);
    assert_eq!(adventure.region.as_deref(), Some("Example Village"));
    assert_eq!((adventure.start_date, adventure.end_date), (None, None));
    let track = adventure.track(TrackKind::Planned).unwrap();
    assert_eq!(track.stats, stats(5000));
    assert_eq!(track.file_names, ["planned.gpx"]);
    assert_eq!(
        bench.store.track_file(id, TrackKind::Planned).unwrap(),
        Some(b"<gpx>5000</gpx>".to_vec())
    );
    assert_eq!(
        bench.store.track_file(id, TrackKind::Tracked).unwrap(),
        None
    );
}

#[test]
fn a_tracked_track_sets_done_widens_the_dates_and_keeps_the_region() {
    let bench = Bench::new();
    let id = bench
        .store
        .save_track(&new("Ridge"), &draft(TrackKind::Planned, 5000))
        .unwrap();
    let mut tracked = draft(TrackKind::Tracked, 5200);
    tracked.days = Some((date(2026, 5, 18), date(2026, 5, 18)));
    tracked.region = Some("Other Village".to_owned());
    bench
        .store
        .save_track(&AdventureTarget::Existing(id), &tracked)
        .unwrap();
    tracked.days = Some((date(2026, 5, 19), date(2026, 5, 20)));
    bench
        .store
        .save_track(&AdventureTarget::Existing(id), &tracked)
        .unwrap();
    let adventure = &bench.store.adventures().unwrap()[0];
    assert_eq!(adventure.status, Status::Done);
    assert_eq!(adventure.start_date, Some(date(2026, 5, 18)));
    assert_eq!(adventure.end_date, Some(date(2026, 5, 20)));
    assert_eq!(adventure.region.as_deref(), Some("Example Village"));
    let kinds: Vec<_> = adventure.tracks.iter().map(|track| track.kind).collect();
    assert_eq!(kinds, [TrackKind::Planned, TrackKind::Tracked]);
}

#[test]
fn a_second_track_of_one_kind_replaces_the_first() {
    let bench = Bench::new();
    let id = bench
        .store
        .save_track(&new("Ridge"), &draft(TrackKind::Planned, 5000))
        .unwrap();
    bench
        .store
        .save_track(
            &AdventureTarget::Existing(id),
            &draft(TrackKind::Planned, 6000),
        )
        .unwrap();
    let adventure = &bench.store.adventures().unwrap()[0];
    assert_eq!(adventure.tracks.len(), 1);
    assert_eq!(adventure.tracks[0].stats.distance_m, 6000);
    assert_eq!(bench.count("tracks"), 1);
}

#[test]
fn an_unknown_adventure_is_an_error_and_writes_nothing() {
    let bench = Bench::new();
    let error = bench
        .store
        .save_track(
            &AdventureTarget::Existing(AdventureId(7)),
            &draft(TrackKind::Planned, 5000),
        )
        .unwrap_err();
    assert!(error.to_string().contains("does not exist"), "{error}");
    assert_eq!(bench.count("tracks"), 0);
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

/// The Outdooractive page of the adventure, which the model does not load before H5.
fn outdooractive_url(bench: &Bench, id: AdventureId) -> Option<String> {
    rusqlite::Connection::open(&bench.path)
        .unwrap()
        .query_row(
            "SELECT outdooractive_url FROM adventures WHERE id = ?1",
            [id.0],
            |row| row.get(0),
        )
        .unwrap()
}

#[test]
fn the_outdooractive_links_join_the_links_one_time_each() {
    let bench = Bench::new();
    let mut planned = draft(TrackKind::Planned, 5000);
    planned.link = Some("https://www.outdooractive.com/r/1".to_owned());
    let id = bench.store.save_track(&new("Ridge"), &planned).unwrap();
    assert_eq!(
        outdooractive_url(&bench, id).as_deref(),
        Some("https://www.outdooractive.com/r/1")
    );
    bench
        .store
        .save_track(&AdventureTarget::Existing(id), &planned)
        .unwrap();
    let mut tracked = draft(TrackKind::Tracked, 5200);
    tracked.link = Some("https://www.outdooractive.com/r/2".to_owned());
    bench
        .store
        .save_track(&AdventureTarget::Existing(id), &tracked)
        .unwrap();
    let adventure = &bench.store.adventures().unwrap()[0];
    let links: Vec<(&str, &str, u32)> = adventure
        .links
        .iter()
        .map(|link| (link.label.as_str(), link.url.as_str(), link.position))
        .collect();
    assert_eq!(
        links,
        [
            (
                "Outdooractive planned",
                "https://www.outdooractive.com/r/1",
                0
            ),
            (
                "Outdooractive tracked",
                "https://www.outdooractive.com/r/2",
                1
            ),
        ]
    );
    // The tracked link does not replace the page of the planned tour.
    assert_eq!(
        outdooractive_url(&bench, id).as_deref(),
        Some("https://www.outdooractive.com/r/1")
    );
}

/// A merge that moves nothing and keeps the fields empty.
pub(super) fn merge(from: AdventureId, into: AdventureId) -> AdventureMerge {
    AdventureMerge {
        from,
        into,
        moves: Vec::new(),
        joined: None,
        notes: String::new(),
        post_notes: String::new(),
        start_date: None,
        end_date: None,
        status: Status::Planned,
    }
}

/// The region, the Outdooractive page and the packing list of an adventure.
fn gaps(bench: &Bench, id: AdventureId) -> (Option<String>, Option<String>, Option<i64>) {
    rusqlite::Connection::open(&bench.path)
        .unwrap()
        .query_row(
            "SELECT region, outdooractive_url, list_id FROM adventures WHERE id = ?1",
            [id.0],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .unwrap()
}

#[test]
fn a_merge_moves_the_tracks_and_the_links_and_fills_the_gaps_of_into() {
    let bench = Bench::new();
    let (weekend, _category, _rows) = bench.filled_category("Weekend", 1);
    let (summer, _category, _rows) = bench.filled_category("Summer", 1);
    let into = bench
        .store
        .save_track(&new("Ridge"), &draft(TrackKind::Planned, 5000))
        .unwrap();
    let mut planned = draft(TrackKind::Planned, 5100);
    planned.link = Some("https://www.outdooractive.com/r/1".to_owned());
    let from = bench.store.save_track(&new("Day 1"), &planned).unwrap();
    let mut tracked = draft(TrackKind::Tracked, 5200);
    tracked.link = Some("https://www.outdooractive.com/r/2".to_owned());
    let existing = AdventureTarget::Existing(from);
    bench.store.save_track(&existing, &tracked).unwrap();
    rusqlite::Connection::open(&bench.path)
        .unwrap()
        .execute_batch(&format!(
            "UPDATE adventures SET region = NULL, list_id = {weekend} WHERE id = {into};
             UPDATE adventures SET region = 'Example Town', list_id = {summer} WHERE id = {from};
             INSERT INTO adventure_links (adventure_id, label, url, position)
                 VALUES ({into}, 'Hut', 'https://example.org/hut', 0),
                        ({from}, 'Hut', 'https://example.org/hut', 2);",
            weekend = weekend.0,
            summer = summer.0,
            into = into.0,
            from = from.0,
        ))
        .unwrap();
    let mut plan = merge(from, into);
    plan.moves = vec![TrackKind::Tracked];
    plan.notes = "Train at 7:12\n\nWater at the hut".to_owned();
    plan.start_date = Some(date(2026, 5, 18));
    plan.end_date = Some(date(2026, 5, 19));
    plan.status = Status::Done;
    assert_eq!(bench.store.merge_adventures(&plan).unwrap(), into);
    let adventures = bench.store.adventures().unwrap();
    assert_eq!(adventures.len(), 1);
    let merged = &adventures[0];
    let distances: Vec<u32> = merged
        .tracks
        .iter()
        .map(|track| track.stats.distance_m)
        .collect();
    assert_eq!(distances, [5000, 5200]);
    assert_eq!(bench.count("tracks"), 2);
    let urls: Vec<&str> = merged.links.iter().map(|link| link.url.as_str()).collect();
    assert_eq!(
        urls,
        [
            "https://example.org/hut",
            "https://www.outdooractive.com/r/1",
            "https://www.outdooractive.com/r/2"
        ]
    );
    assert_eq!(bench.count("adventure_links"), 3);
    assert_eq!(merged.notes, plan.notes);
    assert_eq!(merged.post_notes, "");
    assert_eq!(
        (merged.start_date, merged.end_date, merged.status),
        (plan.start_date, plan.end_date, Status::Done)
    );
    assert_eq!(
        gaps(&bench, into),
        (
            Some("Example Town".to_owned()),
            Some("https://www.outdooractive.com/r/1".to_owned()),
            Some(weekend.0)
        )
    );
}

#[test]
fn a_joined_track_replaces_the_tracked_track_and_sets_done() {
    let bench = Bench::new();
    let into = bench
        .store
        .save_track(&new("Day 2"), &draft(TrackKind::Planned, 5000))
        .unwrap();
    let from = bench
        .store
        .save_track(&new("Day 1"), &draft(TrackKind::Planned, 5100))
        .unwrap();
    let mut joined = draft(TrackKind::Tracked, 9000);
    joined.file_names = vec!["day2.gpx".to_owned(), "day1.gpx".to_owned()];
    joined.days = Some((date(2026, 5, 17), date(2026, 5, 20)));
    let mut plan = merge(from, into);
    plan.start_date = Some(date(2026, 5, 18));
    plan.end_date = Some(date(2026, 5, 19));
    plan.joined = Some(joined.clone());
    bench.store.merge_adventures(&plan).unwrap();
    let merged = &bench.store.adventures().unwrap()[0];
    let track = merged.track(TrackKind::Tracked).unwrap();
    assert_eq!(track.file_names, joined.file_names);
    assert_eq!(track.stats, joined.stats);
    assert_eq!(
        merged.track(TrackKind::Planned).unwrap().stats.distance_m,
        5000
    );
    assert_eq!(
        bench.store.track_file(into, TrackKind::Tracked).unwrap(),
        Some(joined.gpx)
    );
    assert_eq!(merged.status, Status::Done);
    assert_eq!(
        (merged.start_date, merged.end_date),
        (Some(date(2026, 5, 17)), Some(date(2026, 5, 20)))
    );
}

#[test]
fn a_merge_into_itself_or_with_an_unknown_adventure_changes_nothing() {
    let bench = Bench::new();
    let id = bench
        .store
        .save_track(&new("Ridge"), &draft(TrackKind::Planned, 5000))
        .unwrap();
    let before = bench.store.adventures().unwrap();
    let unknown = AdventureId(id.0 + 1);
    for plan in [merge(id, id), merge(unknown, id), merge(id, unknown)] {
        bench.store.merge_adventures(&plan).unwrap_err();
    }
    let mut moving = merge(id, unknown);
    moving.moves = vec![TrackKind::Planned];
    bench.store.merge_adventures(&moving).unwrap_err();
    assert_eq!(bench.store.adventures().unwrap(), before);
}
