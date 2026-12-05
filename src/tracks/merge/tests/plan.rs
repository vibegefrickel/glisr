//! The pure plan: the moves of the tracks, the joined notes, the widened dates and the status.

use jiff::civil::date;

use super::{
    super::plan::{joins, pairing, plan},
    draft,
};
use crate::model::{Adventure, AdventureId, KeepPlanned, Status, Track, TrackKind};

fn track(kind: TrackKind) -> Track {
    let fixture = match kind {
        TrackKind::Planned => "planned.gpx",
        TrackKind::Tracked => "tracked_day1.gpx",
    };
    let draft = draft(fixture, kind, fixture);
    Track {
        kind,
        file_names: draft.file_names,
        areas: Vec::new(),
        area_marks: Vec::new(),
        pois: Vec::new(),
        stats: draft.stats,
    }
}

fn adventure(id: i64, kinds: &[TrackKind]) -> Adventure {
    Adventure {
        id: AdventureId(id),
        name: format!("Adventure {id}"),
        status: Status::Planned,
        start_date: None,
        end_date: None,
        parts: Vec::new(),
        region: None,
        notes: String::new(),
        post_notes: String::new(),
        links: Vec::new(),
        outdooractive_url: None,
        map_layer: crate::model::MapLayer::default(),
        activity: crate::model::Activity::default(),
        group: false,
        list_id: None,
        tracks: kinds.iter().map(|kind| track(*kind)).collect(),
    }
}

const PLANNED: TrackKind = TrackKind::Planned;
const TRACKED: TrackKind = TrackKind::Tracked;

#[test]
fn a_track_moves_only_into_a_gap_or_as_the_kept_planned_track() {
    let moves = |from: &[TrackKind], into: &[TrackKind], keep| {
        plan(&adventure(2, from), &adventure(1, into), keep).moves
    };
    assert_eq!(
        moves(&[PLANNED, TRACKED], &[], KeepPlanned::Into),
        [PLANNED, TRACKED]
    );
    assert!(moves(&[PLANNED], &[PLANNED], KeepPlanned::Into).is_empty());
    assert_eq!(moves(&[PLANNED], &[PLANNED], KeepPlanned::From), [PLANNED]);
    assert!(moves(&[TRACKED], &[TRACKED], KeepPlanned::From).is_empty());
    assert!(moves(&[], &[PLANNED, TRACKED], KeepPlanned::From).is_empty());
    assert_eq!(moves(&[TRACKED], &[PLANNED], KeepPlanned::Into), [TRACKED]);
}

#[test]
fn only_two_tracked_tracks_join() {
    let joined =
        |from: &[TrackKind], into: &[TrackKind]| joins(&adventure(2, from), &adventure(1, into));
    assert!(joined(&[TRACKED], &[PLANNED, TRACKED]));
    assert!(!joined(&[PLANNED], &[PLANNED]));
    assert!(!joined(&[TRACKED], &[PLANNED]));
    let merge = plan(
        &adventure(2, &[TRACKED]),
        &adventure(1, &[TRACKED]),
        KeepPlanned::Into,
    );
    assert!(merge.joined.is_none());
}

#[test]
fn the_notes_join_with_an_empty_line_into_first() {
    let mut from = adventure(2, &[]);
    let mut into = adventure(1, &[]);
    from.notes = "Water at the hut\n".to_owned();
    into.notes = "Train at 7:12\n".to_owned();
    from.post_notes = "Rain on day 2".to_owned();
    into.post_notes = "  \n".to_owned();
    let merge = plan(&from, &into, KeepPlanned::Into);
    assert_eq!(merge.notes, "Train at 7:12\n\nWater at the hut\n");
    assert_eq!(merge.post_notes, "Rain on day 2");
    from.notes = String::new();
    assert_eq!(
        plan(&from, &into, KeepPlanned::Into).notes,
        "Train at 7:12\n"
    );
    assert_eq!((merge.from, merge.into), (AdventureId(2), AdventureId(1)));
}

#[test]
fn the_dates_widen_to_the_earliest_start_and_the_latest_end() {
    let mut from = adventure(2, &[]);
    let mut into = adventure(1, &[]);
    let dates = |from: &Adventure, into: &Adventure| {
        let merge = plan(from, into, KeepPlanned::Into);
        (merge.start_date, merge.end_date)
    };
    assert_eq!(dates(&from, &into), (None, None));
    from.start_date = Some(date(2026, 5, 18));
    from.end_date = Some(date(2026, 5, 19));
    assert_eq!(
        dates(&from, &into),
        (Some(date(2026, 5, 18)), Some(date(2026, 5, 19)))
    );
    into.start_date = Some(date(2026, 5, 20));
    into.end_date = Some(date(2026, 5, 21));
    assert_eq!(
        dates(&from, &into),
        (Some(date(2026, 5, 18)), Some(date(2026, 5, 21)))
    );
    from.end_date = None;
    into.start_date = Some(date(2026, 5, 1));
    assert_eq!(
        dates(&from, &into),
        (Some(date(2026, 5, 1)), Some(date(2026, 5, 21)))
    );
}

#[test]
fn a_merge_with_a_trip_in_parts_takes_the_ranges_of_both_and_joins_the_touching_ones() {
    let first = (date(2026, 5, 2), date(2026, 5, 3));
    let second = (date(2026, 5, 16), date(2026, 5, 17));
    let mut into = adventure(1, &[]);
    (into.start_date, into.end_date) = (Some(first.0), Some(second.1));
    into.parts = vec![first, second];
    let mut from = adventure(2, &[]);
    (from.start_date, from.end_date) = (Some(date(2026, 5, 9)), Some(date(2026, 5, 9)));
    let merge = plan(&from, &into, KeepPlanned::Into);
    let middle = (date(2026, 5, 9), date(2026, 5, 9));
    assert_eq!(merge.parts, vec![first, middle, second]);
    assert_eq!(
        (merge.start_date, merge.end_date),
        (Some(first.0), Some(second.1))
    );
    // A range that touches or overlaps a part joins it.
    (from.start_date, from.end_date) = (Some(date(2026, 5, 4)), Some(date(2026, 5, 5)));
    let merge = plan(&from, &into, KeepPlanned::Into);
    assert_eq!(merge.parts, vec![(first.0, date(2026, 5, 5)), second]);
    // When all ranges join into one, the span is enough.
    (from.start_date, from.end_date) = (Some(first.0), Some(second.1));
    assert_eq!(plan(&from, &into, KeepPlanned::Into).parts, Vec::new());
    // An adventure without dates adds no range.
    let plain = adventure(3, &[]);
    assert_eq!(plan(&from, &plain, KeepPlanned::Into).parts, Vec::new());
}

#[test]
fn a_merge_of_two_plain_adventures_gives_parts_after_a_gap_and_one_range_when_they_touch() {
    let first = (date(2026, 5, 2), date(2026, 5, 3));
    let second = (date(2026, 5, 16), date(2026, 5, 17));
    let mut into = adventure(1, &[]);
    (into.start_date, into.end_date) = (Some(first.0), Some(first.1));
    let mut from = adventure(2, &[]);
    (from.start_date, from.end_date) = (Some(second.0), Some(second.1));
    let merge = plan(&from, &into, KeepPlanned::Into);
    assert_eq!(merge.parts, vec![first, second]);
    assert_eq!(
        (merge.start_date, merge.end_date),
        (Some(first.0), Some(second.1))
    );
    (from.start_date, from.end_date) = (Some(date(2026, 5, 4)), Some(date(2026, 5, 5)));
    assert_eq!(plan(&from, &into, KeepPlanned::Into).parts, Vec::new());
}

#[test]
fn the_status_is_done_if_one_of_them_is_done() {
    let mut from = adventure(2, &[]);
    let mut into = adventure(1, &[]);
    let status = |from: &Adventure, into: &Adventure| plan(from, into, KeepPlanned::Into).status;
    assert_eq!(status(&from, &into), Status::Planned);
    from.status = Status::Done;
    assert_eq!(status(&from, &into), Status::Done);
    from.status = Status::Planned;
    into.status = Status::Done;
    assert_eq!(status(&from, &into), Status::Done);
}

#[test]
fn the_pairing_needs_a_tracked_track_of_the_other_adventure() {
    use TrackKind::{Planned, Tracked};
    let pair = |from: &[TrackKind], into: &[TrackKind]| {
        pairing(&adventure(2, from), &adventure(1, into), KeepPlanned::Into)
    };
    let (from, into) = (AdventureId(2), AdventureId(1));
    assert_eq!(pair(&[Tracked], &[Planned]), Some((into, vec![from])));
    assert_eq!(pair(&[Planned], &[Tracked]), Some((from, vec![into])));
    // The planned track of `into` stays with `y`.
    assert_eq!(
        pair(&[Planned, Tracked], &[Planned, Tracked]),
        Some((into, vec![into, from]))
    );
    assert_eq!(pair(&[Planned], &[Planned]), None);
    assert_eq!(pair(&[Tracked], &[Tracked]), None);
    assert_eq!(pair(&[], &[Planned, Tracked]), None);
}

#[test]
fn the_pairing_follows_the_kept_planned_track() {
    use TrackKind::{Planned, Tracked};
    let pair = |from: &[TrackKind], into: &[TrackKind], keep| {
        pairing(&adventure(2, from), &adventure(1, into), keep)
    };
    let (from, into) = (AdventureId(2), AdventureId(1));
    // `from` has the recording: `y` pairs it with the plan of `into`, `o` with its own plan.
    let both = [Planned, Tracked];
    assert_eq!(
        pair(&both, &[Planned], KeepPlanned::Into),
        Some((into, vec![from]))
    );
    assert_eq!(pair(&both, &[Planned], KeepPlanned::From), None);
    // `into` has the recording: only `o` pairs it with the plan of `from`.
    assert_eq!(pair(&[Planned], &both, KeepPlanned::Into), None);
    assert_eq!(
        pair(&[Planned], &both, KeepPlanned::From),
        Some((from, vec![into]))
    );
    // Without a plan of `from`, `o` keeps the plan of `into`.
    assert_eq!(
        pair(&[Tracked], &[Planned], KeepPlanned::From),
        Some((into, vec![from]))
    );
}
