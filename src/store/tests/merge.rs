//! The merge of two adventures: the tracks, the links, the gaps of `into` and the refusals.

use jiff::civil::date;

use super::{
    Bench,
    adventures::{draft, new},
};
use crate::model::{
    Activity, AdventureId, AdventureMerge, AdventureTarget, MergeSeen, NoteKind, Status, TrackKind,
};

/// The rows of a new adventure without tracks.
fn empty() -> MergeSeen {
    MergeSeen {
        name: None,
        tracks: Vec::new(),
        file_hashes: Vec::new(),
        notes: String::new(),
        post_notes: String::new(),
        start_date: None,
        end_date: None,
        parts: Vec::new(),
        status: Status::Planned,
    }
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
        parts: Vec::new(),
        status: Status::Planned,
        seen_from: empty(),
        seen_into: empty(),
    }
}

/// A merge that moves nothing, with the rows of both adventures as the store has them now.
fn read(bench: &Bench, from: AdventureId, into: AdventureId) -> AdventureMerge {
    let adventures = bench.store.adventures().unwrap();
    let seen = |id: AdventureId| MergeSeen {
        file_hashes: bench.store.file_hashes(id).unwrap(),
        ..MergeSeen::of(
            adventures
                .iter()
                .find(|adventure| adventure.id == id)
                .unwrap(),
        )
    };
    AdventureMerge {
        seen_from: seen(from),
        seen_into: seen(into),
        ..merge(from, into)
    }
}

/// The Outdooractive page of an adventure.
fn page(bench: &Bench, id: AdventureId) -> Option<String> {
    gaps(bench, id).1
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
    let mut plan = read(&bench, from, into);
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
    // `into` keeps its own planned track, so the page of the dropped plan of `from` stays out.
    assert_eq!(
        gaps(&bench, into),
        (Some("Example Town".to_owned()), None, Some(weekend.0))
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
    joined.days = vec![(date(2026, 5, 17), date(2026, 5, 20))];
    let mut plan = read(&bench, from, into);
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

#[test]
fn a_track_or_a_note_that_changed_after_the_read_stops_the_merge() {
    let bench = Bench::new();
    let into = bench
        .store
        .save_track(&new("Ridge"), &draft(TrackKind::Planned, 5000))
        .unwrap();
    let from = bench
        .store
        .save_track(&new("Day 1"), &draft(TrackKind::Tracked, 5100))
        .unwrap();
    let mut plan = read(&bench, from, into);
    plan.moves = vec![TrackKind::Tracked];
    // A second glisr adds a tracked track to `into` after the read.
    bench
        .store
        .save_track(
            &AdventureTarget::Existing(into),
            &draft(TrackKind::Tracked, 5200),
        )
        .unwrap();
    let before = bench.store.adventures().unwrap();
    let error = bench.store.merge_adventures(&plan).unwrap_err();
    assert!(
        error.to_string().contains("changed after the read"),
        "{error}"
    );
    assert_eq!(bench.store.adventures().unwrap(), before);

    let mut plan = read(&bench, from, into);
    plan.moves = Vec::new();
    for kind in [NoteKind::Before, NoteKind::After] {
        bench
            .store
            .set_notes(from, kind, "", "Water at the hut")
            .unwrap();
        bench.store.merge_adventures(&plan).unwrap_err();
        plan = read(&bench, from, into);
    }
    bench.store.merge_adventures(&plan).unwrap();
    assert_eq!(bench.store.adventures().unwrap().len(), 1);
}

/// SQLite gives the id of the removed newest adventure to the next new one. Without tracks,
/// notes and dates, only the name tells the two apart.
#[test]
fn a_new_adventure_with_the_id_of_the_read_one_stops_the_merge() {
    let bench = Bench::new();
    let into = bench.store.add_adventure("Ridge").unwrap();
    let from = bench.store.add_adventure("Coast").unwrap();
    let plan = read(&bench, from, into);
    bench.store.remove_adventure(from).unwrap();
    assert_eq!(bench.store.add_adventure("Valley").unwrap(), from);
    let error = bench.store.merge_adventures(&plan).unwrap_err();
    assert!(
        error.to_string().contains("changed after the read"),
        "{error}"
    );
    assert_eq!(bench.store.adventures().unwrap().len(), 2);
}

#[test]
fn the_page_follows_the_planned_track_that_stays() {
    const INTO: &str = "https://www.outdooractive.com/r/1";
    const FROM: &str = "https://www.outdooractive.com/r/2";
    let bench = Bench::new();
    let planned = |name: &str, url: Option<&str>| {
        let id = bench
            .store
            .save_track(&new(name), &draft(TrackKind::Planned, 5000))
            .unwrap();
        if let Some(url) = url {
            bench.store.set_outdooractive_url(id, url).unwrap();
        }
        id
    };
    let plain = |name: &str, url: Option<&str>| {
        let id = bench.store.add_adventure(name).unwrap();
        if let Some(url) = url {
            bench.store.set_outdooractive_url(id, url).unwrap();
        }
        id
    };
    let merged = |from: AdventureId, into: AdventureId, moves: Vec<TrackKind>| {
        let mut plan = read(&bench, from, into);
        plan.moves = moves;
        bench.store.merge_adventures(&plan).unwrap();
        page(&bench, into)
    };
    // The planned track of `from` replaces the one of `into`, so its page replaces the page.
    let (into, from) = (planned("A", Some(INTO)), planned("B", Some(FROM)));
    assert_eq!(
        merged(from, into, vec![TrackKind::Planned]),
        Some(FROM.to_owned())
    );
    let (into, from) = (planned("C", Some(INTO)), planned("D", None));
    assert_eq!(merged(from, into, vec![TrackKind::Planned]), None);
    // `into` keeps its planned track and its page, even without a page.
    let (into, from) = (planned("E", None), planned("F", Some(FROM)));
    assert_eq!(merged(from, into, Vec::new()), None);
    // Only `into` has a planned track, so a page of `from` without a track stays out.
    let (into, from) = (planned("G", None), plain("H", Some(FROM)));
    assert_eq!(merged(from, into, Vec::new()), None);
    // Without a planned track, the page of `from` fills a gap of `into`.
    let (into, from) = (plain("I", None), plain("J", Some(FROM)));
    assert_eq!(merged(from, into, Vec::new()), Some(FROM.to_owned()));
    let (into, from) = (plain("K", Some(INTO)), plain("L", Some(FROM)));
    assert_eq!(merged(from, into, Vec::new()), Some(INTO.to_owned()));
}

#[test]
fn a_date_the_status_or_a_new_file_with_a_known_name_after_the_read_stops_the_merge() {
    let bench = Bench::new();
    let into = bench
        .store
        .save_track(&new("Ridge"), &draft(TrackKind::Planned, 5000))
        .unwrap();
    let from = bench
        .store
        .save_track(&new("Day 1"), &draft(TrackKind::Tracked, 5100))
        .unwrap();
    let connection = rusqlite::Connection::open(&bench.path).unwrap();
    for change in [
        "UPDATE adventures SET start_date = '2026-06-01' WHERE id = ?1",
        "UPDATE adventures SET end_date = '2026-06-02' WHERE id = ?1",
        "UPDATE adventures SET status = 'done' WHERE id = ?1",
        // A second import of planned.gpx keeps the file names and changes the file.
        "UPDATE tracks SET gpx = CAST('<gpx>5300</gpx>' AS BLOB) WHERE adventure_id = ?1",
    ] {
        let plan = read(&bench, from, into);
        connection.execute(change, [into.0]).unwrap();
        let error = bench.store.merge_adventures(&plan).unwrap_err();
        assert_eq!(
            error.to_string(),
            "\"Ridge\" changed after the read of the merge, nothing merged",
            "{change}"
        );
        assert_eq!(bench.store.adventures().unwrap().len(), 2, "{change}");
    }
    bench
        .store
        .merge_adventures(&read(&bench, from, into))
        .unwrap();
}

#[test]
fn a_merge_keeps_the_activity_and_the_group_of_into() {
    let bench = Bench::new();
    let from = bench.store.add_adventure("Gravel loop").unwrap();
    let into = bench.store.add_adventure("Ridge").unwrap();
    bench.store.set_activity(from, Activity::Bike).unwrap();
    bench.store.set_group(from, true).unwrap();
    bench.store.set_activity(into, Activity::Fastpack).unwrap();
    bench
        .store
        .merge_adventures(&read(&bench, from, into))
        .unwrap();
    let adventures = bench.store.adventures().unwrap();
    assert_eq!(adventures.len(), 1);
    assert_eq!(adventures[0].activity, Activity::Fastpack);
    assert!(!adventures[0].group);
}

#[test]
fn a_change_of_the_parts_after_the_read_stops_the_merge_and_a_merge_writes_its_parts() {
    let bench = Bench::new();
    let into = bench.store.add_adventure("Ridge").unwrap();
    let from = bench.store.add_adventure("Ridge part 2").unwrap();
    let first = (date(2026, 5, 2), date(2026, 5, 3));
    let second = (date(2026, 5, 16), date(2026, 5, 17));
    bench.store.set_ranges(into, &[first, second]).unwrap();
    let plan = read(&bench, from, into);
    // The span stays, and only the parts change.
    let moved = (date(2026, 5, 9), date(2026, 5, 10));
    bench
        .store
        .set_ranges(into, &[first, moved, second])
        .unwrap();
    let error = bench.store.merge_adventures(&plan).unwrap_err();
    assert_eq!(
        error.to_string(),
        "\"Ridge\" changed after the read of the merge, nothing merged"
    );

    let plan = AdventureMerge {
        start_date: Some(first.0),
        end_date: Some(second.1),
        parts: vec![first, second],
        ..read(&bench, from, into)
    };
    bench.store.merge_adventures(&plan).unwrap();
    let adventures = bench.store.adventures().unwrap();
    assert_eq!(adventures.len(), 1);
    assert_eq!(adventures[0].parts, vec![first, second]);
    assert_eq!(bench.count("adventure_parts"), 2);
}
