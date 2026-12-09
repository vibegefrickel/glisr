//! The split of an adventure: the moved track with its POIs, areas and marks, the links of the
//! import, the page, the fields of both adventures, and the refusal of one track.

use jiff::civil::date;

use super::{
    Bench,
    adventures::{draft, new},
};
use crate::model::{
    Activity, Adventure, AdventureId, AdventureSplit, AreaClass, AreaSection, AreaSource,
    AreaWrite, Coordinate, Poi, PoiCategory, Status, TrackKind,
};

const PAGE: &str = "https://www.outdooractive.com/en/route/hiking/ridge/123456789/";

fn adventure(bench: &Bench, id: AdventureId) -> Adventure {
    bench.store.adventure(id).unwrap().unwrap()
}

/// An adventure with both tracks, a POI, an area and its mark on the tracked track, three links
/// and a page.
fn both_tracks(bench: &Bench) -> AdventureId {
    let store = &bench.store;
    let id = store
        .save_track(&new("Ridge"), &draft(TrackKind::Planned, 9000))
        .unwrap();
    store
        .save_track(
            &crate::model::AdventureTarget::Existing(id),
            &draft(TrackKind::Tracked, 9500),
        )
        .unwrap();
    let poi = Poi {
        osm_id: "node/1".to_owned(),
        category: PoiCategory::Bakery,
        name: Some("Invented Bakery".to_owned()),
        at: Coordinate {
            latitude: 50.9,
            longitude: 10.3,
        },
        at_m: 100,
        off_m: 20,
        opening_hours: None,
        tags: std::collections::BTreeMap::new(),
    };
    store
        .replace_pois(
            id,
            TrackKind::Tracked,
            &store.stamp(id, TrackKind::Tracked),
            std::slice::from_ref(&poi),
        )
        .unwrap();
    let section = AreaSection {
        source: AreaSource::Bfn,
        class: AreaClass::Naturschutzgebiet,
        name: "Invented Moor".to_owned(),
        area_id: "NSG-1".to_owned(),
        from_m: 0,
        to_m: 500,
    };
    let write = AreaWrite {
        source: AreaSource::Bfn,
        sections: vec![section],
        mark: crate::model::AreaMark::Set,
    };
    store
        .replace_areas(
            id,
            TrackKind::Tracked,
            &store.stamp(id, TrackKind::Tracked),
            &[write],
        )
        .unwrap();
    for (label, url) in [
        ("Outdooractive planned", "https://example.com/planned"),
        ("Outdooractive tracked", "https://example.com/tracked"),
        ("Hut", "https://example.com/hut"),
    ] {
        store.add_adventure_link(id, label, url).unwrap();
    }
    // `oa` also adds the page as the fourth link, "Outdooractive planned".
    store.set_outdooractive_url(id, PAGE).unwrap();
    id
}

/// The hash of the stored track of `kind`, as the plan of a split reads it. No track gives 0.
fn file_hash(bench: &Bench, from: AdventureId, kind: TrackKind) -> u64 {
    bench
        .store
        .file_hashes(from)
        .unwrap()
        .into_iter()
        .find(|(stored, _)| *stored == kind)
        .map_or(0, |(_, hash)| hash)
}

fn tracked_split(bench: &Bench, from: AdventureId, moves_page: bool) -> AdventureSplit {
    // A test of a missing adventure reads no status and no page.
    let seen = bench.store.adventure(from).unwrap();
    AdventureSplit {
        from,
        kind: TrackKind::Tracked,
        name: "ridge-tour".to_owned(),
        status: Status::Done,
        ranges: vec![(date(2026, 5, 18), date(2026, 5, 19))],
        file_hash: file_hash(bench, from, TrackKind::Tracked),
        remaining_status: Status::Planned,
        moves_page,
        seen_status: seen.as_ref().map_or(Status::Planned, |seen| seen.status),
        seen_page: seen.and_then(|seen| seen.outdooractive_url),
    }
}

#[test]
fn the_tracked_track_moves_with_its_pois_areas_marks_link_and_page() {
    let bench = Bench::new();
    let id = both_tracks(&bench);
    let before = adventure(&bench, id);
    assert_eq!(before.status, Status::Done);
    let moved = before.track(TrackKind::Tracked).unwrap().clone();
    let added = bench
        .store
        .split_adventure(&tracked_split(&bench, id, true))
        .unwrap();
    assert_ne!(added, id);

    let new = adventure(&bench, added);
    assert_eq!(new.name, "ridge-tour");
    assert_eq!(new.status, Status::Done);
    assert_eq!(new.start_date, Some(date(2026, 5, 18)));
    assert_eq!(new.end_date, Some(date(2026, 5, 19)));
    assert_eq!(new.region.as_deref(), Some("Example Village"));
    assert_eq!(new.outdooractive_url.as_deref(), Some(PAGE));
    assert_eq!(new.tracks, vec![moved]);
    let track = new.track(TrackKind::Tracked).unwrap();
    assert_eq!(track.pois.len(), 1);
    assert_eq!(track.areas.len(), 1);
    assert_eq!(track.area_marks, vec![AreaSource::Bfn]);
    let labels = |adventure: &Adventure| {
        adventure
            .links
            .iter()
            .map(|link| (link.label.clone(), link.position))
            .collect::<Vec<_>>()
    };
    // The page moves, so its link moves too, whatever its label.
    assert_eq!(
        labels(&new),
        [
            ("Outdooractive tracked".to_owned(), 0),
            ("Outdooractive planned".to_owned(), 1)
        ]
    );

    let old = adventure(&bench, id);
    assert_eq!(old.status, Status::Planned);
    assert_eq!(old.outdooractive_url, None);
    assert_eq!(old.region.as_deref(), Some("Example Village"));
    assert!(old.track(TrackKind::Tracked).is_none());
    assert!(old.track(TrackKind::Planned).is_some());
    assert_eq!(
        labels(&old),
        [
            ("Outdooractive planned".to_owned(), 0),
            ("Hut".to_owned(), 1)
        ]
    );
}

#[test]
fn the_planned_track_moves_and_a_page_of_another_track_stays() {
    let bench = Bench::new();
    let id = both_tracks(&bench);
    let split = AdventureSplit {
        from: id,
        kind: TrackKind::Planned,
        name: "ridge-plan".to_owned(),
        status: Status::Planned,
        ranges: Vec::new(),
        file_hash: file_hash(&bench, id, TrackKind::Planned),
        remaining_status: Status::Done,
        moves_page: false,
        seen_status: Status::Done,
        seen_page: Some(PAGE.to_owned()),
    };
    let added = bench.store.split_adventure(&split).unwrap();
    let new = adventure(&bench, added);
    assert_eq!(new.status, Status::Planned);
    assert_eq!((new.start_date, new.end_date), (None, None));
    assert_eq!(new.outdooractive_url, None);
    assert!(new.track(TrackKind::Planned).is_some());
    let urls: Vec<&str> = new.links.iter().map(|link| link.url.as_str()).collect();
    // The page stays, so its link stays, though its label names the moved kind.
    assert_eq!(urls, ["https://example.com/planned"]);
    let old = adventure(&bench, id);
    assert_eq!(old.status, Status::Done);
    assert_eq!(old.outdooractive_url.as_deref(), Some(PAGE));
    assert!(old.links.iter().any(|link| link.url == PAGE));
    assert_eq!(old.track(TrackKind::Tracked).unwrap().pois.len(), 1);
}

#[test]
fn an_adventure_with_one_track_or_none_refuses_and_nothing_changes() {
    let bench = Bench::new();
    let id = bench
        .store
        .save_track(&new("Ridge"), &draft(TrackKind::Planned, 9000))
        .unwrap();
    let error = bench
        .store
        .split_adventure(&tracked_split(&bench, id, false))
        .unwrap_err();
    assert!(error.to_string().contains("one track"), "{error:#}");
    assert_eq!(bench.store.adventures().unwrap().len(), 1);
    bench
        .store
        .split_adventure(&tracked_split(&bench, AdventureId(99), false))
        .unwrap_err();
}

#[test]
fn the_new_adventure_takes_the_activity_and_the_group_of_from() {
    let bench = Bench::new();
    let id = both_tracks(&bench);
    bench.store.set_activity(id, Activity::Fastpack).unwrap();
    bench.store.set_group(id, true).unwrap();
    let new = bench
        .store
        .split_adventure(&tracked_split(&bench, id, false))
        .unwrap();
    for id in [id, new] {
        let adventure = adventure(&bench, id);
        assert_eq!(adventure.activity, Activity::Fastpack);
        assert!(adventure.group);
    }
}

#[test]
fn a_tracked_track_that_changed_after_the_plan_refuses_the_split() {
    let bench = Bench::new();
    let id = both_tracks(&bench);
    let split = tracked_split(&bench, id, false);
    bench
        .store
        .save_track(
            &crate::model::AdventureTarget::Existing(id),
            &draft(TrackKind::Tracked, 9700),
        )
        .unwrap();
    let error = bench.store.split_adventure(&split).unwrap_err();
    assert!(error.to_string().contains("changed"), "{error:#}");
    assert_eq!(bench.store.adventures().unwrap().len(), 1);
    assert!(adventure(&bench, id).track(TrackKind::Tracked).is_some());
}

#[test]
fn a_split_of_ranges_with_a_gap_gives_the_new_adventure_two_parts() {
    let bench = Bench::new();
    let id = both_tracks(&bench);
    let parts = vec![
        (date(2026, 5, 2), date(2026, 5, 3)),
        (date(2026, 5, 16), date(2026, 5, 17)),
    ];
    let split = AdventureSplit {
        ranges: parts.clone(),
        ..tracked_split(&bench, id, false)
    };
    let added = bench.store.split_adventure(&split).unwrap();
    let new = adventure(&bench, added);
    assert_eq!(new.ranges(), parts);
    assert_eq!(
        (new.start_date, new.end_date),
        (Some(date(2026, 5, 2)), Some(date(2026, 5, 17)))
    );
}

#[test]
fn the_days_of_the_moved_recording_leave_the_planned_adventure() {
    let bench = Bench::new();
    let id = both_tracks(&bench);
    let recording = (date(2026, 7, 3), date(2026, 7, 3));
    let plan = (date(2027, 8, 1), date(2027, 8, 5));
    bench.store.set_ranges(id, &[recording, plan]).unwrap();
    let split = AdventureSplit {
        ranges: vec![recording],
        ..tracked_split(&bench, id, false)
    };
    bench.store.split_adventure(&split).unwrap();
    let remaining = adventure(&bench, id);
    assert_eq!(remaining.ranges(), [plan]);
    assert_eq!(remaining.start_date, Some(date(2027, 8, 1)));
}

#[test]
fn a_status_or_a_page_that_changed_after_the_plan_stops_the_split() {
    let bench = Bench::new();
    let id = both_tracks(&bench);
    let split = tracked_split(&bench, id, true);
    bench.store.set_status(id, Status::Planned).unwrap();
    let error = bench.store.split_adventure(&split).unwrap_err();
    assert!(error.to_string().contains("nothing split"), "{error:#}");
    bench.store.set_status(id, split.seen_status).unwrap();
    bench
        .store
        .set_outdooractive_url(id, "https://www.outdooractive.com/en/route/hiking/other/1/")
        .unwrap();
    bench.store.split_adventure(&split).unwrap_err();
    assert_eq!(adventure(&bench, id).tracks.len(), 2, "nothing moved");
    let fresh = tracked_split(&bench, id, true);
    bench.store.split_adventure(&fresh).unwrap();
}
