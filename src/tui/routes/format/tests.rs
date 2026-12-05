//! The dates of an adventure, its facets, the second row of a planned and a done entry and the
//! track rows.

use jiff::civil::date;

use super::*;
use crate::model::{AdventureId, Coordinate, Track};

fn track(kind: TrackKind, distance_m: u32) -> Track {
    let at = Coordinate {
        latitude: 50.0,
        longitude: 10.0,
    };
    Track {
        kind,
        file_names: Vec::new(),
        areas: Vec::new(),
        area_marks: Vec::new(),
        pois: Vec::new(),
        stats: Stats {
            distance_m,
            ascent_m: 980,
            descent_m: 950,
            lowest_m: None,
            highest_m: None,
            total_s: None,
            moving_s: None,
            start: at,
            end: at,
            south_west: at,
            north_east: at,
        },
    }
}

fn adventure(status: Status, start: Option<Date>, end: Option<Date>) -> Adventure {
    Adventure {
        id: AdventureId(1),
        name: "Ridge".to_owned(),
        status,
        start_date: start,
        end_date: end,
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
        tracks: vec![
            track(TrackKind::Planned, 60_000),
            track(TrackKind::Tracked, 62_149),
        ],
    }
}

#[test]
fn the_dates_are_as_short_as_they_stay_clear() {
    let (may, june) = (date(2026, 5, 18), date(2026, 6, 2));
    assert_eq!(dates(None, None), "no date");
    assert_eq!(dates(Some(may), None), "18 May 2026");
    assert_eq!(dates(Some(may), Some(may)), "18 May 2026");
    assert_eq!(dates(Some(may), Some(date(2026, 5, 20))), "18–20 May 2026");
    assert_eq!(dates(Some(may), Some(june)), "18 May – 2 Jun 2026");
    assert_eq!(
        dates(Some(date(2026, 12, 30)), Some(date(2027, 1, 2))),
        "30 Dec 2026 – 2 Jan 2027"
    );
}

#[test]
fn a_done_entry_shows_its_tracked_stats_and_days() {
    let done = adventure(Status::Done, Some(date(2026, 4, 3)), Some(date(2026, 4, 5)));
    assert_eq!(second_row(&done), "62.1 km · ↑980 m · 3 days");
    let one_day = adventure(Status::Done, Some(date(2026, 4, 3)), Some(date(2026, 4, 3)));
    assert_eq!(days(&one_day).as_deref(), Some("1 day"));
}

#[test]
fn a_planned_entry_shows_its_date_and_its_planned_distance() {
    let planned = adventure(Status::Planned, Some(date(2026, 6, 14)), None);
    assert_eq!(second_row(&planned), "14 Jun 2026 · 60.0 km · ↑980 m");
    let mut bare = adventure(Status::Planned, None, None);
    bare.tracks.clear();
    assert_eq!(second_row(&bare), "no date");
}

#[test]
fn a_track_row_names_its_kind() {
    let done = adventure(Status::Done, None, None);
    assert_eq!(
        track_row(TrackKind::Tracked, &done).as_deref(),
        Some("tracked  62.1 km · ↑980 m ↓950 m")
    );
    let mut bare = done;
    bare.tracks.clear();
    assert_eq!(track_row(TrackKind::Planned, &bare), None);
}

#[test]
fn a_track_row_names_no_areas_and_the_area_stats_count_them() {
    let mut done = adventure(Status::Done, None, None);
    let section = |name: &str, from_m: u32, to_m: u32| AreaSection {
        source: crate::model::AreaSource::Bfn,
        class: crate::model::AreaClass::Naturschutzgebiet,
        name: name.to_owned(),
        area_id: format!("NSG-{name}"),
        from_m,
        to_m,
    };
    done.tracks[1].areas = vec![section("Invented Moor", 41_200, 44_000)];
    assert_eq!(
        track_row(TrackKind::Tracked, &done).as_deref(),
        Some("tracked  62.1 km · ↑980 m ↓950 m")
    );
    done.tracks[1]
        .areas
        .push(section("Invented Fen", 50_000, 53_300));
    assert_eq!(
        area_stats(&done.tracks[1].areas).as_deref(),
        Some("2 areas, 6.1 km")
    );
    assert_eq!(area_stats(&[]), None);
}

#[test]
fn the_nights_come_from_the_dates() {
    let day = date(2026, 5, 18);
    assert_eq!(nights(None, None), None);
    assert_eq!(nights(None, Some(day)), None);
    assert_eq!(nights(Some(day), None), Some("day trip"));
    assert_eq!(nights(Some(day), Some(day)), Some("day trip"));
    assert_eq!(nights(Some(day), Some(date(2026, 5, 17))), Some("day trip"));
    assert_eq!(
        nights(Some(day), Some(date(2026, 5, 19))),
        Some("overnighter")
    );
    assert_eq!(
        nights(Some(day), Some(date(2026, 5, 22))),
        Some("multi-day")
    );
    assert_eq!(
        nights(Some(date(2026, 12, 31)), Some(date(2027, 1, 1))),
        Some("overnighter")
    );
}

#[test]
fn the_season_comes_from_the_month_of_the_start() {
    let season_of = |month| season(Some(date(2026, month, 1)));
    let seasons: Vec<Option<&str>> = (1..=12).map(season_of).collect();
    let (winter, summer) = (Some("winter"), Some("summer"));
    assert_eq!(
        seasons,
        [
            winter, winter, None, None, None, summer, summer, summer, None, None, None, winter
        ]
    );
    assert_eq!(season(None), None);
}

#[test]
fn the_facets_name_the_activity_the_nights_the_season_and_the_party() {
    let mut walk = adventure(
        Status::Planned,
        Some(date(2026, 1, 10)),
        Some(date(2026, 1, 11)),
    );
    assert_eq!(facets(&walk), "hike · overnighter · winter · solo");
    walk.activity = crate::model::Activity::Fastpack;
    walk.group = true;
    walk.start_date = Some(date(2026, 4, 10));
    walk.end_date = None;
    assert_eq!(facets(&walk), "fastpack · day trip · group");
    walk.start_date = None;
    walk.activity = crate::model::Activity::Bike;
    assert_eq!(facets(&walk), "bike · group");
}

/// A planned adventure in the parts `parts`, with their span.
fn in_parts(parts: Vec<DateRange>) -> Adventure {
    let span = (
        parts.first().map(|part| part.0),
        parts.last().map(|part| part.1),
    );
    Adventure {
        parts,
        ..adventure(Status::Planned, span.0, span.1)
    }
}

#[test]
fn a_trip_in_parts_names_each_part_and_writes_one_shared_year_once() {
    let weekends = in_parts(vec![
        (date(2026, 5, 2), date(2026, 5, 3)),
        (date(2026, 5, 16), date(2026, 5, 17)),
    ]);
    assert_eq!(adventure_dates(&weekends), "2–3 May, 16–17 May 2026");
    let across = in_parts(vec![
        (date(2026, 12, 30), date(2026, 12, 30)),
        (date(2027, 1, 2), date(2027, 1, 3)),
    ]);
    assert_eq!(adventure_dates(&across), "30 Dec 2026, 2–3 Jan 2027");
    let plain = adventure(
        Status::Planned,
        Some(date(2026, 5, 18)),
        Some(date(2026, 5, 20)),
    );
    assert_eq!(adventure_dates(&plain), "18–20 May 2026");
    assert!(second_row(&weekends).starts_with("2–3 May, 16–17 May 2026 · "));
}

#[test]
fn the_facet_of_equal_parts_counts_them_and_mixed_parts_count_the_parts() {
    let weekends = in_parts(vec![
        (date(2026, 5, 2), date(2026, 5, 3)),
        (date(2026, 5, 16), date(2026, 5, 17)),
    ]);
    assert_eq!(facets(&weekends), "hike · overnighter ×2 · solo");
    let mixed = in_parts(vec![
        (date(2026, 1, 2), date(2026, 1, 2)),
        (date(2026, 1, 16), date(2026, 1, 19)),
    ]);
    assert_eq!(facets(&mixed), "hike · 2 parts · winter · solo");
}

#[test]
fn a_done_trip_in_parts_counts_the_days_of_its_parts() {
    let mut weekends = in_parts(vec![
        (date(2026, 5, 2), date(2026, 5, 3)),
        (date(2026, 5, 16), date(2026, 5, 17)),
    ]);
    weekends.status = Status::Done;
    assert_eq!(days(&weekends).as_deref(), Some("4 days"));
}
