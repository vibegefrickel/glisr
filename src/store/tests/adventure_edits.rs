//! The edits of the Routes tab: a new adventure, the name, the dates, the notes, the status,
//! the activity, the group, the Outdooractive page, the removals and the links of an adventure. Each edit stamps
//! `updated_at`.

use jiff::civil::date;

use super::{
    Bench,
    adventures::{draft, stats},
};
use crate::model::{
    Activity, Adventure, AdventureId, AdventureTarget, ListKind, NoteKind, Status, TrackKind,
};
use crate::store::Shown;

/// An old stamp, so a test sees that an edit moves it on.
const OLD: &str = "2000-01-01T00:00:00Z";

impl Bench {
    /// The adventure `id` as the store gives it.
    fn adventure(&self, id: AdventureId) -> Adventure {
        self.store
            .adventures()
            .unwrap()
            .into_iter()
            .find(|adventure| adventure.id == id)
            .unwrap()
    }

    /// Sets `updated_at` back to `OLD`.
    fn age(&self, id: AdventureId) {
        rusqlite::Connection::open(&self.path)
            .unwrap()
            .execute(
                "UPDATE adventures SET updated_at = ?2 WHERE id = ?1",
                (id.0, OLD),
            )
            .unwrap();
    }

    /// `true` when an edit moved `updated_at` on from `OLD`, and sets it back.
    fn touched(&self, id: AdventureId) -> bool {
        let stamp: String = rusqlite::Connection::open(&self.path)
            .unwrap()
            .query_row(
                "SELECT updated_at FROM adventures WHERE id = ?1",
                [id.0],
                |row| row.get(0),
            )
            .unwrap();
        self.age(id);
        stamp != OLD
    }

    /// An adventure with both tracks.
    fn both_tracks(&self, name: &str) -> AdventureId {
        let id = self
            .store
            .save_track(
                &AdventureTarget::New(name.to_owned()),
                &draft(TrackKind::Planned, 5000),
            )
            .unwrap();
        self.store
            .save_track(
                &AdventureTarget::Existing(id),
                &draft(TrackKind::Tracked, 6000),
            )
            .unwrap();
        self.age(id);
        id
    }
}

#[test]
fn add_makes_a_planned_adventure_without_dates_and_tracks() {
    let bench = Bench::new();
    let id = bench.store.add_adventure("Coast walk").unwrap();
    let adventure = bench.adventure(id);
    assert_eq!(adventure.name, "Coast walk");
    assert_eq!(adventure.status, Status::Planned);
    assert_eq!((adventure.start_date, adventure.end_date), (None, None));
    assert!(adventure.tracks.is_empty());
    assert_eq!(adventure.outdooractive_url, None);
}

#[test]
fn the_fields_change_and_each_edit_stamps_updated_at() {
    let bench = Bench::new();
    let id = bench.store.add_adventure("Coast walk").unwrap();
    bench.age(id);
    bench.store.rename_adventure(id, "Coast trail").unwrap();
    assert!(bench.touched(id));
    let days = (date(2026, 5, 18), date(2026, 5, 20));
    bench.store.set_dates(id, Some(days)).unwrap();
    assert!(bench.touched(id));
    bench
        .store
        .set_notes(id, NoteKind::Before, "", "Water at km 12.")
        .unwrap();
    assert!(bench.touched(id));
    bench
        .store
        .set_notes(id, NoteKind::After, "", "Windy.\nGood.")
        .unwrap();
    assert!(bench.touched(id));
    bench.store.set_status(id, Status::Done).unwrap();
    assert!(bench.touched(id));
    let url = "https://www.outdooractive.com/en/route/1";
    bench.store.set_outdooractive_url(id, url).unwrap();
    assert!(bench.touched(id));
    let adventure = bench.adventure(id);
    assert_eq!(adventure.name, "Coast trail");
    assert_eq!(
        (adventure.start_date, adventure.end_date),
        (Some(days.0), Some(days.1))
    );
    assert_eq!(adventure.notes, "Water at km 12.");
    assert_eq!(adventure.post_notes, "Windy.\nGood.");
    assert_eq!(adventure.status, Status::Done);
    assert_eq!(adventure.outdooractive_url.as_deref(), Some(url));
    bench.store.set_dates(id, None).unwrap();
    let adventure = bench.adventure(id);
    assert_eq!((adventure.start_date, adventure.end_date), (None, None));
}

#[test]
fn the_outdooractive_page_joins_the_links_one_time() {
    let bench = Bench::new();
    let id = bench.store.add_adventure("Coast walk").unwrap();
    bench
        .store
        .add_adventure_link(id, "Hut", "https://hut.example")
        .unwrap();
    let url = "https://www.outdooractive.com/en/route/1";
    bench.store.set_outdooractive_url(id, url).unwrap();
    bench.store.set_outdooractive_url(id, url).unwrap();
    let mut planned = draft(TrackKind::Planned, 9000);
    planned.link = Some(url.to_owned());
    bench
        .store
        .save_track(&AdventureTarget::Existing(id), &planned)
        .unwrap();
    let links: Vec<(String, String)> = bench
        .adventure(id)
        .links
        .into_iter()
        .map(|link| (link.label, link.url))
        .collect();
    assert_eq!(
        links,
        [
            ("Hut".to_owned(), "https://hut.example".to_owned()),
            ("Outdooractive planned".to_owned(), url.to_owned()),
        ]
    );
    let other = "https://www.outdooractive.com/en/route/2";
    bench.store.set_outdooractive_url(id, other).unwrap();
    let adventure = bench.adventure(id);
    assert_eq!(adventure.outdooractive_url.as_deref(), Some(other));
    assert_eq!(adventure.links.len(), 3);
    assert_eq!(adventure.links[2].url, other);
    let error = bench
        .store
        .set_outdooractive_url(AdventureId(99), url)
        .unwrap_err();
    assert_eq!(error.to_string(), "the adventure 99 does not exist");
}

#[test]
fn an_edit_of_an_unknown_adventure_is_an_error() {
    let bench = Bench::new();
    let gone = AdventureId(99);
    let error = bench.store.rename_adventure(gone, "x").unwrap_err();
    assert_eq!(error.to_string(), "the adventure 99 does not exist");
    bench.store.set_dates(gone, None).unwrap_err();
    bench.store.remove_adventure(gone).unwrap_err();
    bench
        .store
        .remove_track(gone, TrackKind::Planned)
        .unwrap_err();
    bench
        .store
        .add_adventure_link(gone, "", "https://a.example")
        .unwrap_err();
}

#[test]
fn an_edit_of_the_shown_name_refuses_a_new_adventure_with_the_reused_id() {
    let bench = Bench::new();
    bench.store.add_adventure("Ridge").unwrap();
    let lake = bench.store.add_adventure("Lake").unwrap();
    bench.store.remove_adventure(lake).unwrap();
    // SQLite gives the id of the newest removed row to the next new row.
    let coast = bench.store.add_adventure("Coast").unwrap();
    assert_eq!(coast, lake);
    let shown = |name: &str| Shown {
        id: lake,
        name: Some(name.to_owned()),
    };
    let error = bench.store.remove_adventure(shown("Lake")).unwrap_err();
    assert_eq!(
        error.to_string(),
        "the adventure Lake changed outside glisr"
    );
    bench
        .store
        .rename_adventure(shown("Lake"), "Bay")
        .unwrap_err();
    bench
        .store
        .set_ranges(shown("Lake"), &[(date(2026, 5, 18), date(2026, 5, 18))])
        .unwrap_err();
    let day = date(2026, 5, 18);
    bench
        .store
        .set_dates(shown("Lake"), Some((day, day)))
        .unwrap_err();
    assert_eq!(bench.adventure(coast).name, "Coast");
    assert_eq!(bench.adventure(coast).start_date, None);
    bench.store.rename_adventure(shown("Coast"), "Bay").unwrap();
    bench.store.remove_adventure(shown("Bay")).unwrap();
}

#[test]
fn remove_takes_the_adventure_with_its_tracks_and_links() {
    let bench = Bench::new();
    let ridge = bench.both_tracks("Ridge");
    let coast = bench.store.add_adventure("Coast").unwrap();
    bench
        .store
        .add_adventure_link(ridge, "Hut", "https://hut.example")
        .unwrap();
    bench.store.remove_adventure(ridge).unwrap();
    let adventures = bench.store.adventures().unwrap();
    assert_eq!(adventures.len(), 1);
    assert_eq!(adventures[0].id, coast);
    assert_eq!(
        bench.store.track_file(ridge, TrackKind::Planned).unwrap(),
        None
    );
    let links: i64 = rusqlite::Connection::open(&bench.path)
        .unwrap()
        .query_row("SELECT COUNT(*) FROM adventure_links", [], |row| row.get(0))
        .unwrap();
    assert_eq!(links, 0);
}

#[test]
fn remove_track_keeps_the_other_track() {
    let bench = Bench::new();
    let ridge = bench.both_tracks("Ridge");
    bench.store.remove_track(ridge, TrackKind::Tracked).unwrap();
    assert!(bench.touched(ridge));
    let adventure = bench.adventure(ridge);
    assert_eq!(adventure.tracks.len(), 1);
    assert_eq!(adventure.tracks[0].kind, TrackKind::Planned);
    assert_eq!(adventure.tracks[0].stats, stats(5000));
    let error = bench
        .store
        .remove_track(ridge, TrackKind::Tracked)
        .unwrap_err();
    assert_eq!(
        error.to_string(),
        format!(
            "the tracked track of the adventure {} does not exist",
            ridge.0
        )
    );
}

#[test]
fn the_kind_of_the_only_track_changes_and_both_tracks_refuse() {
    let bench = Bench::new();
    let ridge = bench.both_tracks("Ridge");
    let error = bench
        .store
        .set_track_kind(ridge, TrackKind::Tracked, (None, None), &[])
        .unwrap_err();
    assert!(error.to_string().contains("has 2 tracks"), "{error}");
    bench.store.remove_track(ridge, TrackKind::Tracked).unwrap();
    bench.store.set_status(ridge, Status::Planned).unwrap();
    let day = date(2026, 7, 3);
    bench
        .store
        .set_track_kind(
            ridge,
            TrackKind::Tracked,
            (Some(7200), Some(6000)),
            &[(day, day)],
        )
        .unwrap();
    assert!(bench.touched(ridge));
    let adventure = bench.adventure(ridge);
    assert_eq!(adventure.tracks.len(), 1);
    assert_eq!(adventure.tracks[0].kind, TrackKind::Tracked);
    // A recording has its times, its days and the status done.
    let stats = adventure.tracks[0].stats;
    assert_eq!((stats.total_s, stats.moving_s), (Some(7200), Some(6000)));
    assert_eq!(stats.distance_m, 5000);
    assert_eq!(adventure.status, Status::Done);
    assert_eq!(adventure.ranges(), [(day, day)]);
    // Back to planned: no times, and the status planned.
    bench
        .store
        .set_track_kind(ridge, TrackKind::Planned, (None, None), &[])
        .unwrap();
    let adventure = bench.adventure(ridge);
    assert_eq!(adventure.tracks[0].stats.total_s, None);
    assert_eq!(adventure.status, Status::Planned);
}

#[test]
fn the_links_of_an_adventure_add_update_move_and_go_away() {
    let bench = Bench::new();
    let ridge = bench.store.add_adventure("Ridge").unwrap();
    let coast = bench.store.add_adventure("Coast").unwrap();
    bench.age(ridge);
    let hut = bench
        .store
        .add_adventure_link(ridge, "Hut", "https://hut.example")
        .unwrap();
    assert!(bench.touched(ridge));
    let train = bench
        .store
        .add_adventure_link(ridge, "", "https://train.example")
        .unwrap();
    bench
        .store
        .add_adventure_link(coast, "Ferry", "https://ferry.example")
        .unwrap();
    bench.age(ridge);
    bench
        .store
        .update_adventure_link(ridge, train, "Train", "https://rail.example")
        .unwrap();
    assert!(bench.touched(ridge));
    bench.store.reorder_adventure_link(ridge, train, 0).unwrap();
    assert!(bench.touched(ridge));
    let shown = |bench: &Bench| -> Vec<(String, String, u32)> {
        bench
            .adventure(ridge)
            .links
            .iter()
            .map(|link| (link.label.clone(), link.url.clone(), link.position))
            .collect()
    };
    assert_eq!(
        shown(&bench),
        [
            ("Train".to_owned(), "https://rail.example".to_owned(), 0),
            ("Hut".to_owned(), "https://hut.example".to_owned(), 1),
        ]
    );
    bench.store.remove_adventure_link(ridge, train).unwrap();
    assert!(bench.touched(ridge));
    assert_eq!(
        shown(&bench),
        [("Hut".to_owned(), "https://hut.example".to_owned(), 0)]
    );
    assert_eq!(bench.adventure(coast).links.len(), 1);
    bench.store.remove_adventure_link(ridge, train).unwrap_err();
    bench
        .store
        .update_adventure_link(ridge, train, "", "https://a.example")
        .unwrap_err();
    assert_eq!(bench.adventure(ridge).links[0].id, hut);
    // A link of another adventure refuses, because SQLite reuses the id of a removed link.
    let ferry = bench.adventure(coast).links[0].id;
    let error = bench.store.remove_adventure_link(ridge, ferry).unwrap_err();
    assert!(
        format!("{error:#}").contains("another adventure"),
        "{error:#}"
    );
    bench
        .store
        .reorder_adventure_link(ridge, ferry, 0)
        .unwrap_err();
    assert_eq!(bench.adventure(coast).links.len(), 1);
}

#[test]
fn the_activity_and_the_group_change_and_stamp_updated_at() {
    let bench = Bench::new();
    let id = bench.store.add_adventure("Coast walk").unwrap();
    let adventure = bench.adventure(id);
    assert!(adventure.list_id.is_none());
    assert_eq!(
        (adventure.activity, adventure.group),
        (Activity::Hike, false)
    );
    bench.age(id);
    bench.store.set_activity(id, Activity::Fastpack).unwrap();
    assert!(bench.touched(id));
    bench.store.set_group(id, true).unwrap();
    assert!(bench.touched(id));
    let adventure = bench.adventure(id);
    assert_eq!(
        (adventure.activity, adventure.group),
        (Activity::Fastpack, true)
    );
    bench.store.set_group(id, false).unwrap();
    assert!(!bench.adventure(id).group);
    let gone = AdventureId(99);
    bench.store.set_activity(gone, Activity::Bike).unwrap_err();
    bench.store.set_group(gone, true).unwrap_err();
}

#[test]
fn the_activity_changes_a_linked_trip_list_but_not_a_template() {
    let bench = Bench::new();
    let trip = bench.store.add_list("Coast 2026").unwrap();
    let template = bench.store.add_list("Coast equipment").unwrap();
    bench
        .store
        .set_list_kind(template, ListKind::Winter)
        .unwrap();
    let trip_adventure = bench.store.add_adventure("Coast walk").unwrap();
    let template_adventure = bench.store.add_adventure("Coast ride").unwrap();
    bench
        .store
        .set_packing_list(trip_adventure, Some(trip))
        .unwrap();
    bench
        .store
        .set_packing_list(template_adventure, Some(template))
        .unwrap();
    bench
        .store
        .set_activity(trip_adventure, Activity::Fastpack)
        .unwrap();
    bench
        .store
        .set_activity(template_adventure, Activity::Fastpack)
        .unwrap();
    let library = bench.library();
    let trip_list = library.list(trip).unwrap();
    let linked_template = library.list(template).unwrap();
    assert!(!trip_list.template);
    assert_eq!(trip_list.kind, ListKind::Fastpack);
    assert!(linked_template.template);
    assert_eq!(linked_template.kind, ListKind::Winter);
}
