//! The trips of the Transport tab: the save that replaces the trip of a direction, the removal,
//! the cascade with the adventure and the read of a stored JSON that does not parse.

use rusqlite::Connection;

use super::Bench;
use crate::model::{AdventureId, Direction, Itinerary, Leg, TransitStop, TripDraft};

fn leg(departure: &str, arrival: &str) -> Leg {
    let stop = |name: &str| TransitStop {
        name: name.to_owned(),
        platform: Some("2".to_owned()),
    };
    Leg {
        mode: "REGIONAL_RAIL".to_owned(),
        line: Some("RE 9".to_owned()),
        from: stop("Ashford Hbf"),
        to: stop("Fernhill"),
        departure: departure.parse().unwrap(),
        arrival: arrival.parse().unwrap(),
    }
}

/// A trip of one ride, with the JSON that Transitous would send for it.
fn draft(direction: Direction, departure: &str, arrival: &str) -> TripDraft {
    let json = serde_json::json!({
        "startTime": departure,
        "endTime": arrival,
        "transfers": 0,
        "legs": [{
            "mode": "REGIONAL_RAIL",
            "from": { "name": "Ashford Hbf", "track": "2" },
            "to": { "name": "Fernhill", "track": "2" },
            "startTime": departure,
            "endTime": arrival,
            "displayName": "RE 9"
        }]
    });
    TripDraft {
        direction,
        origin: "Ashford".to_owned(),
        destination: "Fernhill".to_owned(),
        itinerary: Itinerary {
            departure: departure.parse().unwrap(),
            arrival: arrival.parse().unwrap(),
            transfers: 0,
            legs: vec![leg(departure, arrival)],
        },
        json: json.to_string(),
    }
}

#[test]
fn a_saved_trip_loads_with_its_legs_and_a_second_save_replaces_it() {
    let bench = Bench::new();
    let id = bench.store.add_adventure("Ridge walk").unwrap();
    let outbound = draft(
        Direction::Outbound,
        "2026-05-18T05:12:00Z",
        "2026-05-18T07:12:00Z",
    );
    bench.store.save_trip(id, &outbound).unwrap();
    let back = draft(
        Direction::Return,
        "2026-05-20T15:00:00Z",
        "2026-05-20T17:00:00Z",
    );
    bench.store.save_trip(id, &back).unwrap();
    let trips = bench.store.trips().unwrap();
    assert_eq!(trips.len(), 2);
    assert_eq!(trips[0].direction, Direction::Outbound);
    assert_eq!(trips[0].adventure, id);
    assert_eq!(trips[0].itinerary, outbound.itinerary);
    assert_eq!(trips[0].origin, "Ashford");
    assert_eq!(trips[1].direction, Direction::Return);
    let later = draft(
        Direction::Outbound,
        "2026-05-18T06:12:00Z",
        "2026-05-18T08:12:00Z",
    );
    bench.store.save_trip(id, &later).unwrap();
    let trips = bench.store.trips().unwrap();
    assert_eq!(trips.len(), 2);
    assert_eq!(trips[0].itinerary, later.itinerary);
}

#[test]
fn a_trip_of_an_unknown_adventure_is_an_error() {
    let bench = Bench::new();
    let outbound = draft(
        Direction::Outbound,
        "2026-05-18T05:12:00Z",
        "2026-05-18T07:12:00Z",
    );
    let error = bench
        .store
        .save_trip(AdventureId(9), &outbound)
        .unwrap_err();
    assert!(format!("{error:#}").contains("does not exist"), "{error:#}");
    assert!(bench.store.trips().unwrap().is_empty());
}

#[test]
fn a_removal_takes_one_direction_and_a_missing_trip_is_an_error() {
    let bench = Bench::new();
    let id = bench.store.add_adventure("Ridge walk").unwrap();
    for direction in Direction::ALL {
        let trip = draft(direction, "2026-05-18T05:12:00Z", "2026-05-18T07:12:00Z");
        bench.store.save_trip(id, &trip).unwrap();
    }
    bench.store.remove_trip(id, Direction::Outbound).unwrap();
    let trips = bench.store.trips().unwrap();
    assert_eq!(trips.len(), 1);
    assert_eq!(trips[0].direction, Direction::Return);
    let error = bench
        .store
        .remove_trip(id, Direction::Outbound)
        .unwrap_err();
    assert!(format!("{error:#}").contains("outbound trip"), "{error:#}");
}

#[test]
fn the_removal_of_the_adventure_takes_its_trips() {
    let bench = Bench::new();
    let id = bench.store.add_adventure("Ridge walk").unwrap();
    let trip = draft(
        Direction::Return,
        "2026-05-18T05:12:00Z",
        "2026-05-18T07:12:00Z",
    );
    bench.store.save_trip(id, &trip).unwrap();
    bench.store.remove_adventure(id).unwrap();
    assert!(bench.store.trips().unwrap().is_empty());
}

#[test]
fn a_stored_json_that_does_not_parse_gives_a_trip_without_legs() {
    let bench = Bench::new();
    let id = bench.store.add_adventure("Ridge walk").unwrap();
    let trip = draft(
        Direction::Outbound,
        "2026-05-18T05:12:00Z",
        "2026-05-18T07:12:00Z",
    );
    bench.store.save_trip(id, &trip).unwrap();
    let connection = Connection::open(&bench.path).unwrap();
    connection
        .execute("UPDATE trips SET itinerary = 'broken'", [])
        .unwrap();
    let trips = bench.store.trips().unwrap();
    assert!(trips[0].itinerary.legs.is_empty());
    assert_eq!(trips[0].itinerary.departure, trip.itinerary.departure);
    connection
        .execute("UPDATE trips SET departure = 'soon'", [])
        .unwrap();
    let error = bench.store.trips().unwrap_err();
    assert!(
        format!("{error:#}").contains("read the trip time soon"),
        "{error:#}"
    );
}

#[test]
fn a_version_7_file_gets_the_table_of_the_trips() {
    let bench = Bench::new();
    let id = bench.store.add_adventure("Ridge walk").unwrap();
    Connection::open(&bench.path)
        .unwrap()
        .execute_batch(
            "DROP TABLE area_fetches; DROP TABLE pois; DROP TABLE areas; DROP TABLE trips; PRAGMA user_version=7;",
        )
        .unwrap();
    let store = crate::store::Store::open(&bench.path).unwrap();
    assert!(store.trips().unwrap().is_empty());
    let trip = draft(
        Direction::Outbound,
        "2026-05-18T05:12:00Z",
        "2026-05-18T07:12:00Z",
    );
    store.save_trip(id, &trip).unwrap();
    assert_eq!(store.trips().unwrap().len(), 1);
}

#[test]
fn a_merge_moves_a_trip_of_from_only_into_a_missing_direction_of_into() {
    let bench = Bench::new();
    let from = bench.store.add_adventure("Ridge walk").unwrap();
    let into = bench.store.add_adventure("Ridge tour").unwrap();
    let kept = draft(
        Direction::Outbound,
        "2026-05-18T05:12:00Z",
        "2026-05-18T07:12:00Z",
    );
    let dropped = draft(
        Direction::Outbound,
        "2026-05-18T09:12:00Z",
        "2026-05-18T11:12:00Z",
    );
    let moved = draft(
        Direction::Return,
        "2026-05-20T15:12:00Z",
        "2026-05-20T17:12:00Z",
    );
    bench.store.save_trip(into, &kept).unwrap();
    bench.store.save_trip(from, &dropped).unwrap();
    bench.store.save_trip(from, &moved).unwrap();
    bench
        .store
        .merge_adventures(&super::merge::merge(from, into))
        .unwrap();
    let trips = bench.store.trips().unwrap();
    let found: Vec<_> = trips
        .iter()
        .map(|trip| (trip.adventure, trip.direction, trip.itinerary.departure))
        .collect();
    assert_eq!(
        found,
        [
            (into, Direction::Outbound, kept.itinerary.departure),
            (into, Direction::Return, moved.itinerary.departure),
        ]
    );
}

#[test]
fn a_stored_direction_that_is_unknown_is_an_error() {
    let bench = Bench::new();
    let id = bench.store.add_adventure("Ridge walk").unwrap();
    let trip = draft(
        Direction::Outbound,
        "2026-05-18T05:12:00Z",
        "2026-05-18T07:12:00Z",
    );
    bench.store.save_trip(id, &trip).unwrap();
    Connection::open(&bench.path)
        .unwrap()
        .execute_batch(
            "PRAGMA ignore_check_constraints = ON; UPDATE trips SET direction = 'sideways';",
        )
        .unwrap();
    let error = bench.store.trips().unwrap_err();
    assert!(
        format!("{error:#}").contains("unknown trip direction sideways"),
        "{error:#}"
    );
}
