//! The transports of the Transport tab: the save alone or with a link, the link and its removal,
//! a taken direction, the removal of a transport and of an adventure, the merge, the migration
//! from version 11 and the read of a stored JSON that does not parse.

use rusqlite::Connection;

use super::Bench;
use crate::model::{
    AdventureId, Attachment, Direction, Itinerary, Leg, TransitStop, Trip, TripDraft, TripId,
};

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
fn draft(departure: &str, arrival: &str) -> TripDraft {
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

/// The link of `direction` of the adventure `adventure`.
const fn link(adventure: AdventureId, direction: Direction) -> Attachment {
    Attachment {
        adventure,
        direction,
    }
}

/// The id and the link of each stored transport, by the departure.
fn links(trips: &[Trip]) -> Vec<(TripId, Option<Attachment>)> {
    trips
        .iter()
        .map(|trip| (trip.id, trip.attachment))
        .collect()
}

const OUT: (&str, &str) = ("2026-05-18T05:12:00Z", "2026-05-18T07:12:00Z");
const LATER: (&str, &str) = ("2026-05-18T09:12:00Z", "2026-05-18T11:12:00Z");
const BACK: (&str, &str) = ("2026-05-20T15:12:00Z", "2026-05-20T17:12:00Z");

#[test]
fn a_transport_saves_alone_and_loads_with_its_legs_by_the_departure() {
    let bench = Bench::new();
    let back = bench.store.save_trip(&draft(BACK.0, BACK.1), None).unwrap();
    let out = bench.store.save_trip(&draft(OUT.0, OUT.1), None).unwrap();
    let trips = bench.store.trips().unwrap();
    assert_eq!(links(&trips), [(out, None), (back, None)]);
    let trip = &trips[0];
    assert_eq!(trip.origin, "Ashford");
    assert_eq!(trip.destination, "Fernhill");
    assert_eq!(trip.itinerary.departure, OUT.0.parse().unwrap());
    assert_eq!(trip.itinerary.legs.len(), 1);
    assert_eq!(trip.itinerary.legs[0].line.as_deref(), Some("RE 9"));
    assert!(trip.fetched_at > jiff::Timestamp::UNIX_EPOCH);
}

#[test]
fn a_linked_save_takes_the_direction_and_the_old_transport_stays_alone() {
    let bench = Bench::new();
    let id = bench.store.add_adventure("Ridge walk").unwrap();
    let outbound = link(id, Direction::Outbound);
    let first = bench
        .store
        .save_trip(&draft(OUT.0, OUT.1), Some(outbound))
        .unwrap();
    let back = bench
        .store
        .save_trip(&draft(BACK.0, BACK.1), Some(link(id, Direction::Return)))
        .unwrap();
    let second = bench
        .store
        .save_trip(&draft(LATER.0, LATER.1), Some(outbound))
        .unwrap();
    assert_eq!(
        links(&bench.store.trips().unwrap()),
        [
            (first, None),
            (second, Some(outbound)),
            (back, Some(link(id, Direction::Return)))
        ]
    );
    let error = bench
        .store
        .save_trip(
            &draft(OUT.0, OUT.1),
            Some(link(AdventureId(99), Direction::Outbound)),
        )
        .unwrap_err();
    assert!(format!("{error:#}").contains("adventure"), "{error:#}");
    assert_eq!(bench.count("trips"), 3);
}

#[test]
fn a_link_frees_its_direction_and_a_removal_of_the_link_keeps_the_transport() {
    let bench = Bench::new();
    let id = bench.store.add_adventure("Ridge walk").unwrap();
    let outbound = link(id, Direction::Outbound);
    let first = bench.store.save_trip(&draft(OUT.0, OUT.1), None).unwrap();
    let second = bench
        .store
        .save_trip(&draft(LATER.0, LATER.1), None)
        .unwrap();
    bench.store.attach_trip(first, outbound).unwrap();
    bench.store.attach_trip(second, outbound).unwrap();
    assert_eq!(
        links(&bench.store.trips().unwrap()),
        [(first, None), (second, Some(outbound))]
    );
    bench
        .store
        .attach_trip(second, link(id, Direction::Return))
        .unwrap();
    bench.store.detach_trip(second).unwrap();
    assert_eq!(
        links(&bench.store.trips().unwrap()),
        [(first, None), (second, None)]
    );
    for error in [
        bench.store.attach_trip(TripId(99), outbound).unwrap_err(),
        bench
            .store
            .attach_trip(first, link(AdventureId(99), Direction::Return))
            .unwrap_err(),
        bench.store.detach_trip(TripId(99)).unwrap_err(),
    ] {
        assert!(format!("{error:#}").contains("does not exist"), "{error:#}");
    }
}

#[test]
fn a_removal_takes_one_transport_and_a_missing_transport_is_an_error() {
    let bench = Bench::new();
    let id = bench.store.add_adventure("Ridge walk").unwrap();
    let out = bench
        .store
        .save_trip(&draft(OUT.0, OUT.1), Some(link(id, Direction::Outbound)))
        .unwrap();
    let back = bench.store.save_trip(&draft(BACK.0, BACK.1), None).unwrap();
    bench.store.remove_trip(out).unwrap();
    assert_eq!(links(&bench.store.trips().unwrap()), [(back, None)]);
    assert_eq!(bench.store.adventures().unwrap().len(), 1);
    let error = bench.store.remove_trip(out).unwrap_err();
    assert!(
        format!("{error:#}").contains(&format!("the transport {} does not exist", out.0)),
        "{error:#}"
    );
}

#[test]
fn the_removal_of_the_adventure_keeps_its_transports_without_the_link() {
    let bench = Bench::new();
    let id = bench.store.add_adventure("Ridge walk").unwrap();
    let out = bench
        .store
        .save_trip(&draft(OUT.0, OUT.1), Some(link(id, Direction::Outbound)))
        .unwrap();
    let back = bench
        .store
        .save_trip(&draft(BACK.0, BACK.1), Some(link(id, Direction::Return)))
        .unwrap();
    bench.store.remove_adventure(id).unwrap();
    assert_eq!(
        links(&bench.store.trips().unwrap()),
        [(out, None), (back, None)]
    );
    let connection = Connection::open(&bench.path).unwrap();
    let directions: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM trips WHERE direction IS NOT NULL",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(directions, 0);
}

#[test]
fn the_foreign_key_drops_the_link_when_an_adventure_goes_without_the_store() {
    let bench = Bench::new();
    let id = bench.store.add_adventure("Ridge walk").unwrap();
    let out = bench
        .store
        .save_trip(&draft(OUT.0, OUT.1), Some(link(id, Direction::Outbound)))
        .unwrap();
    let connection = Connection::open(&bench.path).unwrap();
    connection
        .execute_batch("PRAGMA foreign_keys=ON; DELETE FROM adventures;")
        .unwrap();
    assert_eq!(links(&bench.store.trips().unwrap()), [(out, None)]);
}

#[test]
fn the_table_refuses_a_second_transport_of_a_direction_and_a_link_without_a_direction() {
    let bench = Bench::new();
    let id = bench.store.add_adventure("Ridge walk").unwrap();
    bench
        .store
        .save_trip(&draft(OUT.0, OUT.1), Some(link(id, Direction::Outbound)))
        .unwrap();
    let connection = Connection::open(&bench.path).unwrap();
    let copy = "INSERT INTO trips (adventure_id, direction, origin, destination, departure,
                    arrival, transfers, itinerary, fetched_at)
                SELECT adventure_id, ?1, origin, destination, departure, arrival, transfers,
                    itinerary, fetched_at FROM trips";
    connection.execute(copy, ["outbound"]).unwrap_err();
    connection.execute(copy, [None::<String>]).unwrap_err();
}

#[test]
fn a_stored_json_that_does_not_parse_gives_a_trip_without_legs() {
    let bench = Bench::new();
    let trip = draft(OUT.0, OUT.1);
    bench.store.save_trip(&trip, None).unwrap();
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
            &format!("{} DROP TABLE area_fetches; DROP TABLE pois; DROP TABLE areas; DROP TABLE trips; ALTER TABLE rows DROP COLUMN packed; ALTER TABLE lists DROP COLUMN template; PRAGMA user_version=7;", super::UNDO_V14),
        )
        .unwrap();
    let store = crate::store::Store::open(&bench.path).unwrap();
    assert!(store.trips().unwrap().is_empty());
    store
        .save_trip(&draft(OUT.0, OUT.1), Some(link(id, Direction::Outbound)))
        .unwrap();
    assert_eq!(store.trips().unwrap().len(), 1);
}

#[test]
fn a_version_11_file_keeps_every_trip_with_its_id_and_its_link() {
    let bench = Bench::new();
    let ridge = bench.store.add_adventure("Ridge walk").unwrap();
    let lake = bench.store.add_adventure("Lake loop").unwrap();
    let connection = Connection::open(&bench.path).unwrap();
    connection
        .execute_batch(
            "DROP TABLE trips;
             CREATE TABLE trips (
                 id INTEGER PRIMARY KEY,
                 adventure_id INTEGER NOT NULL REFERENCES adventures(id) ON DELETE CASCADE,
                 direction TEXT NOT NULL CHECK (direction IN ('outbound', 'return')),
                 origin TEXT NOT NULL,
                 destination TEXT NOT NULL,
                 departure TEXT NOT NULL,
                 arrival TEXT NOT NULL,
                 transfers INTEGER NOT NULL,
                 itinerary TEXT NOT NULL,
                 fetched_at TEXT NOT NULL,
                 UNIQUE (adventure_id, direction)
             );
             ALTER TABLE rows DROP COLUMN packed; ALTER TABLE lists DROP COLUMN template; PRAGMA user_version=11;",
        )
        .unwrap();
    connection.execute_batch(super::UNDO_V14).unwrap();
    let rows = [
        (4, ridge, "outbound", OUT),
        (7, ridge, "return", BACK),
        (9, lake, "outbound", LATER),
    ];
    for (id, adventure, direction, (departure, arrival)) in rows {
        connection
            .execute(
                "INSERT INTO trips VALUES (?1, ?2, ?3, 'Ashford', 'Fernhill', ?4, ?5, 0, ?6,
                     '2026-05-01T10:00:00Z')",
                (
                    id,
                    adventure.0,
                    direction,
                    departure,
                    arrival,
                    &draft(departure, arrival).json,
                ),
            )
            .unwrap();
    }
    drop(connection);
    let store = crate::store::Store::open(&bench.path).unwrap();
    assert_eq!(
        links(&store.trips().unwrap()),
        [
            (TripId(4), Some(link(ridge, Direction::Outbound))),
            (TripId(9), Some(link(lake, Direction::Outbound))),
            (TripId(7), Some(link(ridge, Direction::Return))),
        ]
    );
    assert_eq!(store.trips().unwrap()[0].itinerary.legs.len(), 1);
    let alone = store.save_trip(&draft(OUT.0, OUT.1), None).unwrap();
    assert_eq!(alone, TripId(10));
    store.remove_adventure(ridge).unwrap();
    assert_eq!(store.trips().unwrap().len(), 4);
}

#[test]
fn a_merge_moves_a_transport_of_from_only_into_a_missing_direction_of_into() {
    let bench = Bench::new();
    let from = bench.store.add_adventure("Ridge walk").unwrap();
    let into = bench.store.add_adventure("Ridge tour").unwrap();
    let kept = bench
        .store
        .save_trip(&draft(OUT.0, OUT.1), Some(link(into, Direction::Outbound)))
        .unwrap();
    let alone = bench
        .store
        .save_trip(
            &draft(LATER.0, LATER.1),
            Some(link(from, Direction::Outbound)),
        )
        .unwrap();
    let moved = bench
        .store
        .save_trip(&draft(BACK.0, BACK.1), Some(link(from, Direction::Return)))
        .unwrap();
    bench
        .store
        .merge_adventures(&super::merge::merge(from, into))
        .unwrap();
    assert_eq!(
        links(&bench.store.trips().unwrap()),
        [
            (kept, Some(link(into, Direction::Outbound))),
            (alone, None),
            (moved, Some(link(into, Direction::Return))),
        ]
    );
}

#[test]
fn a_stored_direction_that_is_unknown_is_an_error() {
    let bench = Bench::new();
    bench.store.save_trip(&draft(OUT.0, OUT.1), None).unwrap();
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
