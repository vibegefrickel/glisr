//! The migrations of the trips from version 7, 11 and 14.

use rusqlite::Connection;

use super::trips::{BACK, LATER, OUT, draft, links};
use super::{Bench, UNDO_V15};
use crate::model::{AdventureId, TransportId, TransportKind};

#[test]
fn a_version_7_file_gets_the_tables_of_the_transports() {
    let bench = Bench::new();
    let id = bench.store.add_adventure("Ridge walk").unwrap();
    Connection::open(&bench.path)
        .unwrap()
        .execute_batch(
            &format!("{} DROP TABLE area_fetches; DROP TABLE pois; DROP TABLE areas; DROP TABLE trips; ALTER TABLE rows DROP COLUMN packed; ALTER TABLE lists DROP COLUMN template; PRAGMA user_version=7;", super::UNDO_V14),
        )
        .unwrap();
    let store = crate::store::Store::open(&bench.path).unwrap();
    assert!(store.transports().unwrap().is_empty());
    store
        .save_transport(&draft(OUT.0, OUT.1), Some(id.into()))
        .unwrap();
    assert_eq!(store.transports().unwrap().len(), 1);
}

/// A row of a trips table of version 11 to 14: the id, the adventure, the direction and the
/// times.
type OldTrip<'a> = (
    i64,
    Option<AdventureId>,
    Option<&'a str>,
    (&'a str, &'a str),
);

/// Writes `rows` into a trips table of version 11 to 14.
fn insert_old_trips(connection: &Connection, rows: &[OldTrip<'_>]) {
    for &(id, adventure, direction, (departure, arrival)) in rows {
        connection
            .execute(
                "INSERT INTO trips (id, adventure_id, direction, origin, destination,
                     departure, arrival, transfers, itinerary, fetched_at)
                 VALUES (?1, ?2, ?3, 'Ashford', 'Fernhill', ?4, ?5, 0, ?6,
                     '2026-05-01T10:00:00Z')",
                (
                    id,
                    adventure.map(|adventure| adventure.0),
                    direction,
                    departure,
                    arrival,
                    &draft(departure, arrival).json,
                ),
            )
            .unwrap();
    }
}

#[test]
fn a_version_11_file_keeps_every_trip_and_its_link() {
    let bench = Bench::new();
    let ridge = bench.store.add_adventure("Ridge walk").unwrap();
    let lake = bench.store.add_adventure("Lake loop").unwrap();
    let connection = Connection::open(&bench.path).unwrap();
    connection.execute_batch(super::UNDO_V14).unwrap();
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
    insert_old_trips(
        &connection,
        &[
            (4, Some(ridge), Some("outbound"), OUT),
            (7, Some(ridge), Some("return"), BACK),
            (9, Some(lake), Some("outbound"), LATER),
        ],
    );
    drop(connection);
    let store = crate::store::Store::open(&bench.path).unwrap();
    let transports = store.transports().unwrap();
    assert_eq!(
        links(&transports),
        [
            (TransportId(1), Some(ridge), Some(BACK.0.to_owned())),
            (TransportId(2), Some(lake), None),
        ]
    );
    assert_eq!(transports[0].there.itinerary.legs.len(), 1);
    store.remove_adventure(ridge).unwrap();
    assert_eq!(store.transports().unwrap().len(), 2);
}

#[test]
fn a_version_14_file_makes_one_transport_per_adventure_and_one_per_lone_row() {
    let bench = Bench::new();
    let ridge = bench.store.add_adventure("Ridge walk").unwrap();
    let lake = bench.store.add_adventure("Lake loop").unwrap();
    let connection = Connection::open(&bench.path).unwrap();
    connection
        .execute_batch(&format!("{UNDO_V15} PRAGMA user_version=14;"))
        .unwrap();
    insert_old_trips(
        &connection,
        &[
            (3, None, None, LATER),
            (5, Some(ridge), Some("outbound"), OUT),
            (6, Some(ridge), Some("return"), BACK),
            (8, Some(lake), Some("return"), BACK),
        ],
    );
    // The way back of Ridge walk starts at another stop, as after a hike from one village to
    // the next.
    let back = serde_json::json!({
        "startTime": BACK.0,
        "endTime": BACK.1,
        "transfers": 0,
        "legs": [{
            "mode": "REGIONAL_RAIL",
            "from": { "name": "Glenwood" },
            "to": { "name": "Ashford Hbf" },
            "startTime": BACK.0,
            "endTime": BACK.1
        }]
    });
    connection
        .execute(
            "UPDATE trips SET origin = 'Glenwood', destination = 'Ashford', itinerary = ?1
             WHERE id = 6",
            [back.to_string()],
        )
        .unwrap();
    drop(connection);
    let store = crate::store::Store::open(&bench.path).unwrap();
    let transports = store.transports().unwrap();
    assert_eq!(
        links(&transports),
        [
            (TransportId(1), Some(ridge), Some(BACK.0.to_owned())),
            (TransportId(2), Some(lake), None),
            (TransportId(3), None, None),
        ]
    );
    assert_eq!(transports[0].kind(), TransportKind::BackFromAnotherPlace);
    assert_eq!(transports[0].gap(), Some(("Fernhill", "Glenwood")));
    assert_eq!(
        transports[1].there.itinerary.departure,
        BACK.0.parse().unwrap()
    );
    assert_eq!(
        transports[2].there.itinerary.departure,
        LATER.0.parse().unwrap()
    );
    assert_eq!(store.transports().unwrap().len(), 3);
    let connection = Connection::open(&bench.path).unwrap();
    let version: u32 = connection
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(version, crate::store::schema::SCHEMA_VERSION);
}
