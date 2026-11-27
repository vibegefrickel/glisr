//! The merge of two adventures: the tracks, the links, the gaps of `into` and the refusals.

use jiff::civil::date;

use super::{
    Bench,
    adventures::{draft, new},
};
use crate::model::{AdventureId, AdventureMerge, AdventureTarget, Status, TrackKind};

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
