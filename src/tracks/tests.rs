//! The lookup of an adventure and the summary of the stats.

use super::*;
use crate::model::Status;

fn adventure(id: i64, name: &str) -> Adventure {
    Adventure {
        id: AdventureId(id),
        name: name.to_owned(),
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
        tracks: Vec::new(),
    }
}

fn stats() -> Stats {
    let at = Coordinate {
        latitude: 50.0,
        longitude: 10.0,
    };
    Stats {
        distance_m: 169_349,
        ascent_m: 3420,
        descent_m: 3180,
        lowest_m: Some(210),
        highest_m: Some(970),
        total_s: Some(41 * 3600 + 20 * 60 + 59),
        moving_s: Some(33 * 3600 + 5 * 60),
        start: at,
        end: at,
        south_west: at,
        north_east: at,
    }
}

#[test]
fn an_adventure_is_found_by_its_name_or_its_id() {
    let adventures = [adventure(1, "Ridge Trail"), adventure(2, "Valley Loop")];
    assert_eq!(
        find_adventure(&adventures, " ridge trail ").unwrap().id,
        AdventureId(1)
    );
    assert_eq!(find_adventure(&adventures, "2").unwrap().id, AdventureId(2));
    let error = find_adventure(&adventures, "Lake").unwrap_err();
    assert!(error.to_string().contains("glisr route list"), "{error}");
}

#[test]
fn two_adventures_with_one_name_ask_for_an_id() {
    let adventures = [adventure(1, "Trip"), adventure(4, "trip")];
    let error = find_adventure(&adventures, "Trip").unwrap_err();
    assert!(error.to_string().contains("use an id: 1, 4"), "{error}");
}

#[test]
fn the_summary_names_the_distance_the_climb_the_heights_and_the_times() {
    assert_eq!(
        summary(&stats()),
        "169.3 km · ↑3420 m ↓3180 m · 210–970 m · 41:20 h, moving 33:05 h"
    );
    let plain = Stats {
        lowest_m: None,
        highest_m: None,
        total_s: None,
        moving_s: None,
        ..stats()
    };
    assert_eq!(summary(&plain), "169.3 km · ↑3420 m ↓3180 m");
}

#[test]
fn a_closed_output_is_an_error_of_the_list() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("glisr.sqlite3")).unwrap();
    list::list(&store, &mut crate::test_support::FailingWriter("")).unwrap_err();
}
