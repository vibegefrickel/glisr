//! The save of an imported track: the new adventure, the replace, the dates, the region, the GPX
//! file and the Outdooractive links.

use jiff::civil::date;

use super::{
    Bench,
    adventures::{draft, new, stats},
};
use crate::{
    model::{AdventureId, AdventureTarget, Status, TrackKind},
    store::{Seen, Shown},
};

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
    tracked.days = vec![(date(2026, 5, 18), date(2026, 5, 18))];
    tracked.region = Some("Other Village".to_owned());
    bench
        .store
        .save_track(&AdventureTarget::Existing(id), &tracked)
        .unwrap();
    tracked.days = vec![(date(2026, 5, 19), date(2026, 5, 20))];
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

/// The Outdooractive page of the adventure, read straight from its column.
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

#[test]
fn a_planned_track_without_a_link_clears_the_page_and_keeps_the_link_row() {
    let bench = Bench::new();
    let mut planned = draft(TrackKind::Planned, 5000);
    planned.source = crate::model::TrackSource::Outdooractive;
    planned.link = Some("https://www.outdooractive.com/r/1".to_owned());
    let id = bench.store.save_track(&new("Ridge"), &planned).unwrap();
    // A tracked track without a link keeps the page.
    bench
        .store
        .save_track(
            &AdventureTarget::Existing(id),
            &draft(TrackKind::Tracked, 5200),
        )
        .unwrap();
    assert!(outdooractive_url(&bench, id).is_some());
    bench
        .store
        .save_track(
            &AdventureTarget::Existing(id),
            &draft(TrackKind::Planned, 6000),
        )
        .unwrap();
    assert_eq!(outdooractive_url(&bench, id), None);
    assert_eq!(bench.store.adventures().unwrap()[0].links.len(), 1);
}

#[test]
fn a_page_set_by_hand_stays_when_a_plan_without_a_link_replaces_another_plan() {
    let bench = Bench::new();
    let id = bench
        .store
        .save_track(&new("Ridge"), &draft(TrackKind::Planned, 5000))
        .unwrap();
    bench
        .store
        .set_outdooractive_url(id, "https://www.outdooractive.com/r/2")
        .unwrap();
    bench
        .store
        .save_track(
            &AdventureTarget::Existing(id),
            &draft(TrackKind::Planned, 6000),
        )
        .unwrap();
    assert_eq!(
        outdooractive_url(&bench, id).as_deref(),
        Some("https://www.outdooractive.com/r/2")
    );
}

#[test]
fn a_planned_track_sets_its_region_and_a_tracked_track_only_fills_one() {
    let bench = Bench::new();
    let id = bench
        .store
        .save_track(&new("Ridge"), &draft(TrackKind::Planned, 5000))
        .unwrap();
    let region = |bench: &Bench| bench.store.adventures().unwrap()[0].region.clone();
    let existing = AdventureTarget::Existing(id);
    let mut tracked = draft(TrackKind::Tracked, 5200);
    tracked.region = Some("Tracked Village".to_owned());
    bench.store.save_track(&existing, &tracked).unwrap();
    assert_eq!(region(&bench).as_deref(), Some("Example Village"));
    let mut planned = draft(TrackKind::Planned, 6000);
    planned.region = Some("New Village".to_owned());
    bench.store.save_track(&existing, &planned).unwrap();
    assert_eq!(region(&bench).as_deref(), Some("New Village"));
    // A failed lookup keeps the region.
    planned.region = None;
    bench.store.save_track(&existing, &planned).unwrap();
    assert_eq!(region(&bench).as_deref(), Some("New Village"));
}

#[test]
fn a_track_that_changed_after_the_seen_read_refuses_the_save() {
    let bench = Bench::new();
    let id = bench
        .store
        .save_track(&new("Ridge"), &draft(TrackKind::Planned, 5000))
        .unwrap();
    let seen = Seen::now(&bench.store, id, TrackKind::Planned).unwrap();
    assert!(seen.is_some());
    let replaced = draft(TrackKind::Planned, 6000);
    let shown = || Shown::from(id);
    bench
        .store
        .save_seen_track(shown(), seen.as_ref(), &replaced)
        .unwrap();
    // The store now has the track of 6000 m, not the track that `seen` read.
    let error = bench
        .store
        .save_seen_track(shown(), seen.as_ref(), &draft(TrackKind::Planned, 7000))
        .unwrap_err();
    assert_eq!(
        error.to_string(),
        "the planned track of \"Ridge\" changed during the import. Nothing imported. Import the \
         file again."
    );
    let adventure = &bench.store.adventures().unwrap()[0];
    assert_eq!(adventure.tracks[0].stats.distance_m, 6000);
    // A track that went away is a change too.
    let error = bench
        .store
        .save_seen_track(shown(), None, &draft(TrackKind::Planned, 7000))
        .unwrap_err();
    assert!(
        error.to_string().contains("changed during the import"),
        "{error}"
    );
}

#[test]
fn a_reused_id_with_another_name_refuses_the_save() {
    let bench = Bench::new();
    let id = bench
        .store
        .save_track(&new("Ridge"), &draft(TrackKind::Planned, 5000))
        .unwrap();
    let shown = Shown {
        id,
        name: Some("Coast".to_owned()),
    };
    let error = bench
        .store
        .save_seen_track(shown, None, &draft(TrackKind::Tracked, 5200))
        .unwrap_err();
    assert_eq!(
        error.to_string(),
        "the adventure Coast changed outside glisr"
    );
    assert_eq!(bench.count("tracks"), 1);
}
