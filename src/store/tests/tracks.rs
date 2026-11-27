//! The save of an imported track: the new adventure, the replace, the dates, the region, the GPX
//! file and the Outdooractive links.

use jiff::civil::date;

use super::{
    Bench,
    adventures::{draft, new, stats},
};
use crate::model::{AdventureId, AdventureTarget, Status, TrackKind};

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
