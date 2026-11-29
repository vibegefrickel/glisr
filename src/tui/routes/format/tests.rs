//! The dates of an adventure, its facets, the second row of a planned and a done entry, the track
//! rows and the trips row.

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
fn a_track_row_counts_its_areas_and_the_km_inside() {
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
        Some("tracked  62.1 km · ↑980 m ↓950 m · 1 area, 2.8 km")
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

fn trip(direction: crate::model::Direction, origin: &str, departure: &str) -> Trip {
    let departure: jiff::Timestamp = departure.parse().unwrap();
    Trip {
        id: crate::model::TripId(1),
        attachment: Some(crate::model::Attachment {
            adventure: AdventureId(1),
            direction,
        }),
        origin: origin.to_owned(),
        destination: "Fernhill".to_owned(),
        itinerary: crate::model::Itinerary {
            departure,
            arrival: departure,
            transfers: 0,
            legs: Vec::new(),
        },
        fetched_at: departure,
    }
}

#[test]
fn the_trips_row_shows_each_departure_with_its_start_place() {
    use crate::model::Direction::{Outbound, Return};
    let zone = TimeZone::UTC;
    let out = trip(Outbound, "Ashford Hbf", "2026-05-18T05:12:00Z");
    let back = trip(Return, "Fernhill", "2026-05-20T16:48:00Z");
    assert_eq!(trips_row(None, None, &zone), None);
    assert_eq!(
        trips_row(Some(&out), Some(&back), &zone).as_deref(),
        Some("out Mon 18 May 05:12 Ashford Hbf · back Wed 20 May 16:48 Fernhill")
    );
    assert_eq!(
        trips_row(None, Some(&back), &zone).as_deref(),
        Some("back Wed 20 May 16:48 Fernhill")
    );
    assert_eq!(
        trips_row(Some(&out), None, &zone).as_deref(),
        Some("out Mon 18 May 05:12 Ashford Hbf")
    );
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
