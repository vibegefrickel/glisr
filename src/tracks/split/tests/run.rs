//! `glisr route split` and `split` on a store below a tempdir: the question, `n`, `--yes`, the
//! name, the status and the dates, and the refusal of one track.

use jiff::civil::date;

use super::{Bench, draft};
use crate::{
    model::{AdventureId, AdventureTarget, Status, TrackKind},
    store::Shown,
    tracks::split::{question, split},
};

#[test]
fn n_keeps_all() {
    let bench = Bench::new();
    let id = bench.both_tracks();
    let before = bench.adventures();
    let (result, output) = bench.run("Ridge", TrackKind::Tracked, false, "n\n");
    result.unwrap();
    assert_eq!(
        output,
        "Move the tracked track of \"Ridge\" into a new adventure \"ridge-tour\"? [y/N] Nothing \
         split.\n"
    );
    assert_eq!(bench.adventures(), before);
    assert_eq!(bench.adventure(id).tracks.len(), 2);
}

#[test]
fn y_moves_the_tracked_track_into_a_done_adventure_with_its_days() {
    let bench = Bench::new();
    let id = bench.both_tracks();
    let (result, output) = bench.run("ridge", TrackKind::Tracked, false, "y\n");
    result.unwrap();
    let adventures = bench.adventures();
    assert_eq!(adventures.len(), 2);
    let new = adventures
        .iter()
        .find(|adventure| adventure.id != id)
        .unwrap();
    assert_eq!(new.name, "ridge-tour");
    assert_eq!(new.status, Status::Done);
    assert_eq!(new.start_date, Some(date(2026, 5, 18)));
    assert_eq!(new.end_date, Some(date(2026, 5, 19)));
    assert_eq!(new.region.as_deref(), Some("Example Village"));
    assert_eq!(new.tracks.len(), 1);
    assert_eq!(
        new.tracks[0].file_names,
        vec!["t987654321_ridge-tour.gpx".to_owned()]
    );
    let old = bench.adventure(id);
    assert_eq!(old.status, Status::Planned);
    assert!(old.track(TrackKind::Planned).is_some());
    assert!(old.track(TrackKind::Tracked).is_none());
    assert!(output.starts_with(&format!(
        "Move the tracked track of \"Ridge\" into a new adventure \"ridge-tour\"? [y/N] Moved \
         the tracked track of \"Ridge\" into the adventure {} \"ridge-tour\".\n  tracked: ",
        new.id.0
    )));
}

#[test]
fn yes_moves_the_planned_track_without_the_question() {
    let bench = Bench::new();
    let id = bench.both_tracks();
    let (result, output) = bench.run("Ridge", TrackKind::Planned, true, "");
    result.unwrap();
    assert!(
        output.starts_with("Moved the planned track of \"Ridge\""),
        "{output}"
    );
    let new = bench
        .adventures()
        .into_iter()
        .find(|adventure| adventure.id != id)
        .unwrap();
    assert_eq!(new.name, "ridge-trail");
    assert_eq!(new.status, Status::Planned);
    assert_eq!((new.start_date, new.end_date), (None, None));
    assert_eq!(bench.adventure(id).status, Status::Done);
}

#[test]
fn an_adventure_with_one_track_refuses_before_the_question() {
    let bench = Bench::new();
    let planned = draft("planned.gpx", TrackKind::Planned, "ridge.gpx");
    let id = bench
        .store
        .save_track(&AdventureTarget::New("Ridge".to_owned()), &planned)
        .unwrap();
    let (result, output) = bench.run("Ridge", TrackKind::Tracked, false, "y\n");
    assert_eq!(
        result.unwrap_err().to_string(),
        "\"Ridge\" has one track. A split needs a planned and a tracked track."
    );
    assert_eq!(output, "");
    assert_eq!(bench.adventures().len(), 1);
    split(
        &bench.store,
        id,
        TrackKind::Planned,
        &jiff::tz::TimeZone::UTC,
    )
    .unwrap_err();
}

#[test]
fn split_by_id_returns_the_new_adventure_and_a_gone_id_is_an_error() {
    let bench = Bench::new();
    let id = bench.both_tracks();
    let zone = jiff::tz::TimeZone::UTC;
    let other = Shown {
        id,
        name: Some("Lake".to_owned()),
    };
    let error = split(&bench.store, other, TrackKind::Tracked, &zone).unwrap_err();
    assert_eq!(
        error.to_string(),
        "the adventure Lake changed outside glisr"
    );
    assert_eq!(bench.adventures().len(), 1);
    let added = split(&bench.store, id, TrackKind::Tracked, &zone).unwrap();
    assert_eq!(bench.adventure(added).name, "ridge-tour");
    let error = split(&bench.store, AdventureId(99), TrackKind::Tracked, &zone).unwrap_err();
    assert_eq!(error.to_string(), "the adventure 99 is gone");
    assert_eq!(
        question("Ridge", TrackKind::Planned, "ridge-trail"),
        "Move the planned track of \"Ridge\" into a new adventure \"ridge-trail\"?"
    );
}

#[test]
fn a_closed_output_is_an_error() {
    let bench = Bench::new();
    bench.both_tracks();
    let result = super::super::run(
        &bench.store,
        "Ridge",
        TrackKind::Tracked,
        true,
        &jiff::tz::TimeZone::UTC,
        &mut &b""[..],
        &mut crate::test_support::FailingWriter(""),
    );
    result.unwrap_err();
}

#[test]
fn the_link_in_the_moved_file_moves_the_page_of_a_renamed_file() {
    let bench = Bench::new();
    let page = "https://www.outdooractive.com/en/route/hiking/ridge/555/";
    let mut planned = draft("planned.gpx", TrackKind::Planned, "ridge plan.gpx");
    let text = String::from_utf8(planned.gpx).unwrap().replace(
        "<trk>",
        &format!("<metadata><link href=\"{page}\"/></metadata>\n  <trk>"),
    );
    planned.gpx = text.into_bytes();
    // The import sets the page from the link of the file.
    planned.link = Some(page.to_owned());
    let id = bench
        .store
        .save_track(&AdventureTarget::New("Ridge".to_owned()), &planned)
        .unwrap();
    let tracked = draft("tracked_day1.gpx", TrackKind::Tracked, "day1.gpx");
    bench
        .store
        .save_track(&AdventureTarget::Existing(id), &tracked)
        .unwrap();
    assert_eq!(bench.adventure(id).outdooractive_url.as_deref(), Some(page));
    let (result, _) = bench.run("Ridge", TrackKind::Planned, true, "");
    result.unwrap();
    let new = bench
        .adventures()
        .into_iter()
        .find(|adventure| adventure.id != id)
        .unwrap();
    assert_eq!(new.name, "ridge plan");
    assert_eq!(new.outdooractive_url.as_deref(), Some(page));
    assert_eq!(new.links.len(), 1);
    assert_eq!(bench.adventure(id).outdooractive_url, None);
}

#[test]
fn a_tracked_track_over_a_gap_gives_the_new_adventure_two_parts() {
    let bench = Bench::new();
    let planned = draft("planned.gpx", TrackKind::Planned, "plan.gpx");
    let id = bench
        .store
        .save_track(&AdventureTarget::New("Ridge".to_owned()), &planned)
        .unwrap();
    let tracked = draft("tracked_weekends.gpx", TrackKind::Tracked, "weekends.gpx");
    bench
        .store
        .save_track(&AdventureTarget::Existing(id), &tracked)
        .unwrap();
    let added = split(
        &bench.store,
        id,
        TrackKind::Tracked,
        &jiff::tz::TimeZone::UTC,
    )
    .unwrap();
    let may = |day| date(2026, 5, day);
    assert_eq!(
        bench.adventure(added).ranges(),
        [(may(2), may(2)), (may(16), may(16))]
    );
}
