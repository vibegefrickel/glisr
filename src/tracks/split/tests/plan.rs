//! The pure plan of a split: the name, the statuses, the dates, the page and the refusal.

use jiff::civil::date;

use crate::{
    model::{Adventure, AdventureId, Coordinate, MapLayer, Stats, Status, Track, TrackKind},
    tracks::split::plan::{Moved, name, plan, refusal},
};

fn track(kind: TrackKind, file_name: &str) -> Track {
    let start = Coordinate {
        latitude: 50.9,
        longitude: 10.3,
    };
    Track {
        kind,
        file_names: vec![file_name.to_owned()],
        stats: Stats {
            distance_m: 1000,
            ascent_m: 0,
            descent_m: 0,
            lowest_m: None,
            highest_m: None,
            total_s: None,
            moving_s: None,
            start,
            end: start,
            south_west: start,
            north_east: start,
        },
        areas: Vec::new(),
        area_marks: Vec::new(),
        pois: Vec::new(),
    }
}

/// "Ridge" with the planned file `t123456789_ridge-trail.gpx` and the tracked file `tracked`.
fn ridge(tracked: &str, page: Option<&str>) -> Adventure {
    Adventure {
        id: AdventureId(4),
        name: "Ridge".to_owned(),
        status: Status::Done,
        start_date: Some(date(2026, 5, 18)),
        end_date: Some(date(2026, 5, 19)),
        parts: Vec::new(),
        region: None,
        notes: String::new(),
        post_notes: String::new(),
        links: Vec::new(),
        outdooractive_url: page.map(str::to_owned),
        tracks: vec![
            track(TrackKind::Planned, "t123456789_ridge-trail.gpx"),
            track(TrackKind::Tracked, tracked),
        ],
        map_layer: MapLayer::default(),
        activity: crate::model::Activity::default(),
        group: false,
        list_id: None,
    }
}

const PAGE: &str = "https://www.outdooractive.com/en/route/hiking/ridge/123456789/";

#[test]
fn the_name_drops_the_folder_the_extension_and_the_id() {
    let adventure = ridge("/tmp/tours/t987654321_ridge-tour.gpx", None);
    assert_eq!(name(&adventure, TrackKind::Planned), "ridge-trail");
    assert_eq!(name(&adventure, TrackKind::Tracked), "ridge-tour");
    for (file, expected) in [
        ("t123456_morning.gpx", "morning"),
        // Only a `t` with 6 digits or more is an id: a date or a short number stays.
        ("20261127_harz.gpx", "20261127_harz"),
        ("t12345_short.gpx", "t12345_short"),
        ("1_tour.gpx", "1_tour"),
        ("evening walk.gpx", "evening walk"),
        ("t_tour.gpx", "t_tour"),
        ("t123456.gpx", "t123456"),
        ("t123456_.gpx", "Ridge tracked"),
        ("", "Ridge tracked"),
    ] {
        assert_eq!(
            name(&ridge(file, None), TrackKind::Tracked),
            expected,
            "{file}"
        );
    }
}

#[test]
fn a_tracked_split_makes_a_done_adventure_with_its_days() {
    let adventure = ridge("t987654321_ridge-tour.gpx", Some(PAGE));
    let days = vec![(date(2026, 5, 20), date(2026, 5, 21))];
    let moved = Moved {
        days: days.clone(),
        link: None,
        file_hash: 7,
    };
    let split = plan(&adventure, TrackKind::Tracked, &moved).unwrap();
    assert_eq!(split.from, AdventureId(4));
    assert_eq!(split.name, "ridge-tour");
    assert_eq!(split.status, Status::Done);
    assert_eq!((split.ranges, split.file_hash), (days, 7));
    assert_eq!(split.remaining_status, Status::Planned);
    // The page names the planned file, so it stays.
    assert!(!split.moves_page);
}

#[test]
fn a_planned_split_makes_a_planned_adventure_without_dates_and_takes_its_page() {
    let adventure = ridge("t987654321_ridge-tour.gpx", Some(PAGE));
    let split = plan(&adventure, TrackKind::Planned, &Moved::default()).unwrap();
    assert_eq!(split.name, "ridge-trail");
    assert_eq!(split.status, Status::Planned);
    assert!(split.ranges.is_empty());
    assert_eq!(split.remaining_status, Status::Done);
    assert!(split.moves_page);
}

#[test]
fn only_the_whole_id_moves_the_page() {
    for (page, moves) in [
        ("https://www.outdooractive.com/r/987654321", true),
        ("https://www.outdooractive.com/r/9876543210", false),
        ("https://www.outdooractive.com/r/87654321", false),
    ] {
        let adventure = ridge("t987654321_ridge-tour.gpx", Some(page));
        let split = plan(&adventure, TrackKind::Tracked, &Moved::default()).unwrap();
        assert_eq!(split.moves_page, moves, "{page}");
    }
    // A file name with a short id moves no page with that number.
    let adventure = ridge("t1_tour.gpx", Some("https://www.outdooractive.com/r/1"));
    let split = plan(&adventure, TrackKind::Tracked, &Moved::default()).unwrap();
    assert!(!split.moves_page);
    let adventure = ridge("t987654321_ridge-tour.gpx", None);
    assert!(
        !plan(&adventure, TrackKind::Tracked, &Moved::default())
            .unwrap()
            .moves_page
    );
}

#[test]
fn an_adventure_with_one_track_refuses() {
    let mut adventure = ridge("t987654321_ridge-tour.gpx", None);
    assert_eq!(refusal(&adventure), None);
    adventure.tracks.pop();
    let reason = refusal(&adventure).unwrap();
    assert_eq!(
        reason,
        "\"Ridge\" has one track. A split needs a planned and a tracked track."
    );
    let error = plan(&adventure, TrackKind::Planned, &Moved::default()).unwrap_err();
    assert_eq!(error.to_string(), reason);
}

#[test]
fn the_link_in_the_moved_file_moves_the_page_without_an_id_in_the_file_name() {
    let page = "https://www.outdooractive.com/en/route/hiking/ridge/555/";
    // The user renamed the planned file, so its name has no id.
    let mut adventure = ridge("t987654321_ridge-tour.gpx", Some(page));
    adventure.tracks[0].file_names = vec!["ridge plan.gpx".to_owned()];
    let moved = |link: &str| Moved {
        link: Some(link.to_owned()),
        ..Moved::default()
    };
    let split = plan(&adventure, TrackKind::Planned, &moved(page)).unwrap();
    assert!(split.moves_page);
    let other = "https://www.outdooractive.com/en/route/hiking/ridge/666/";
    let split = plan(&adventure, TrackKind::Planned, &moved(other)).unwrap();
    assert!(!split.moves_page);
    let split = plan(&adventure, TrackKind::Planned, &Moved::default()).unwrap();
    assert!(!split.moves_page);
}
