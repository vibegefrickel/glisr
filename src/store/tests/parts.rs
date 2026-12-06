//! The date ranges of an adventure in parts: the span in the adventure row, the parts in
//! `adventure_parts`, the import that widens them or adds a part and the migration to version 16.

use jiff::civil::date;
use rusqlite::Connection;

use super::{
    Bench, UNDO_V16,
    adventures::{draft, new},
};
use crate::{
    model::{AdventureId, AdventureTarget, DateRange, TrackDraft, TrackKind},
    store::Store,
};

/// The first weekend and the third weekend of May 2026.
fn weekends() -> [DateRange; 2] {
    [
        (date(2026, 5, 2), date(2026, 5, 3)),
        (date(2026, 5, 16), date(2026, 5, 17)),
    ]
}

impl Bench {
    /// The span and the parts of the adventure `id` as the store gives them.
    fn dates_of(&self, id: AdventureId) -> (Option<DateRange>, Vec<DateRange>) {
        let adventure = self
            .store
            .adventures()
            .unwrap()
            .into_iter()
            .find(|adventure| adventure.id == id)
            .unwrap();
        (
            adventure.start_date.zip(adventure.end_date),
            adventure.parts,
        )
    }
}

#[test]
fn two_ranges_store_the_span_and_the_parts_and_one_range_removes_the_parts() {
    let bench = Bench::new();
    let id = bench.store.add_adventure("Ridge").unwrap();
    let [first, second] = weekends();
    bench.store.set_ranges(id, &[first, second]).unwrap();
    assert_eq!(
        bench.dates_of(id),
        (Some((first.0, second.1)), vec![first, second])
    );
    assert_eq!(bench.count("adventure_parts"), 2);
    bench.store.set_ranges(id, &[first]).unwrap();
    assert_eq!(bench.dates_of(id), (Some(first), Vec::new()));
    assert_eq!(bench.count("adventure_parts"), 0);
    bench.store.set_ranges(id, &[first, second]).unwrap();
    // The save of a transport does not replace the parts.
    let error = bench.store.set_dates(id, Some(first)).unwrap_err();
    assert!(
        format!("{error:#}").contains("a trip in parts"),
        "{error:#}"
    );
    assert_eq!(bench.count("adventure_parts"), 2);
    bench.store.set_ranges(id, &[]).unwrap();
    assert_eq!(bench.dates_of(id), (None, Vec::new()));
    assert_eq!(bench.count("adventure_parts"), 0);
    bench
        .store
        .set_ranges(AdventureId(99), &[first])
        .unwrap_err();
}

#[test]
fn a_removed_adventure_takes_its_parts() {
    let bench = Bench::new();
    let id = bench.store.add_adventure("Ridge").unwrap();
    bench.store.set_ranges(id, &weekends()).unwrap();
    bench.store.remove_adventure(id).unwrap();
    assert_eq!(bench.count("adventure_parts"), 0);
}

impl Bench {
    /// Saves a tracked track with `days` into the adventure `id`.
    fn import_days(&self, id: AdventureId, days: DateRange) {
        let tracked = TrackDraft {
            days: vec![days],
            ..draft(TrackKind::Tracked, 5100)
        };
        self.store
            .save_track(&AdventureTarget::Existing(id), &tracked)
            .unwrap();
    }
}

#[test]
fn an_import_of_the_next_day_widens_the_range_of_a_plain_adventure() {
    let bench = Bench::new();
    let id = bench
        .store
        .save_track(&new("Ridge"), &draft(TrackKind::Planned, 5000))
        .unwrap();
    let [first, _] = weekends();
    bench.store.set_dates(id, Some(first)).unwrap();
    bench.import_days(id, (date(2026, 5, 4), date(2026, 5, 4)));
    assert_eq!(
        bench.dates_of(id),
        (Some((first.0, date(2026, 5, 4))), Vec::new())
    );
}

#[test]
fn an_import_after_a_gap_gives_a_new_part_and_days_over_the_gap_join_the_parts() {
    let bench = Bench::new();
    let id = bench
        .store
        .save_track(&new("Ridge"), &draft(TrackKind::Planned, 5000))
        .unwrap();
    let [first, second] = weekends();
    bench.store.set_dates(id, Some(first)).unwrap();
    bench.import_days(id, second);
    assert_eq!(
        bench.dates_of(id),
        (Some((first.0, second.1)), vec![first, second])
    );
    assert_eq!(bench.count("adventure_parts"), 2);
    bench.import_days(id, (date(2026, 5, 15), date(2026, 5, 15)));
    let widened = (date(2026, 5, 15), second.1);
    assert_eq!(
        bench.dates_of(id),
        (Some((first.0, second.1)), vec![first, widened])
    );
    bench.import_days(id, (date(2026, 5, 1), date(2026, 5, 18)));
    let whole = (date(2026, 5, 1), date(2026, 5, 18));
    assert_eq!(bench.dates_of(id), (Some(whole), Vec::new()));
    assert_eq!(bench.count("adventure_parts"), 0);
}

#[test]
fn a_version_15_file_gets_the_table_of_the_parts_and_keeps_its_dates() {
    let mut bench = Bench::new();
    let id = bench.store.add_adventure("Ridge").unwrap();
    let days = (date(2026, 5, 2), date(2026, 5, 3));
    bench.store.set_dates(id, Some(days)).unwrap();
    Connection::open(&bench.path)
        .unwrap()
        .execute_batch(&format!("{UNDO_V16} PRAGMA user_version=15;"))
        .unwrap();
    bench.store = Store::open(&bench.path).unwrap();
    assert_eq!(bench.dates_of(id), (Some(days), Vec::new()));
    assert_eq!(bench.count("adventure_parts"), 0);
    bench.store.set_ranges(id, &weekends()).unwrap();
    assert_eq!(bench.count("adventure_parts"), 2);
}
