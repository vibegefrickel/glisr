//! The transports of the Transport tab: the save of a way there alone or with a link, the save of
//! a way back, the link and its removal, the removal of a transport and of an adventure, the
//! merge, the migrations from version 7, 11 and 14, and the read of a stored JSON that does not
//! parse.

use rusqlite::Connection;

use super::{Bench, UNDO_V15};
use crate::model::{
    AdventureId, Itinerary, Leg, TransitStop, Transport, TransportId, TransportKind, TripDraft,
};

fn leg(departure: &str, arrival: &str) -> Leg {
    let stop = |name: &str| TransitStop {
        name: name.to_owned(),
        platform: Some("2".to_owned()),
        point: None,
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
            "from": { "name": "Ashford Hbf", "track": "2", "lat": 51.3, "lon": 12.3 },
            "to": { "name": "Fernhill", "track": "2", "lat": 50.9, "lon": 12.8 },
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

/// The id, the adventure and the departure of the way back of a stored transport.
type Link = (TransportId, Option<AdventureId>, Option<String>);

/// The id, the adventure and the departure of the way back of each stored transport.
fn links(transports: &[Transport]) -> Vec<Link> {
    transports
        .iter()
        .map(|transport| {
            let back = transport
                .back
                .as_ref()
                .map(|back| back.itinerary.departure.to_string());
            (transport.id, transport.adventure, back)
        })
        .collect()
}

const OUT: (&str, &str) = ("2026-05-18T05:12:00Z", "2026-05-18T07:12:00Z");
const LATER: (&str, &str) = ("2026-05-18T09:12:00Z", "2026-05-18T11:12:00Z");
const BACK: (&str, &str) = ("2026-05-20T15:12:00Z", "2026-05-20T17:12:00Z");

#[test]
fn a_transport_saves_alone_and_loads_with_its_legs() {
    let bench = Bench::new();
    let first = bench
        .store
        .save_transport(&draft(BACK.0, BACK.1), None)
        .unwrap();
    let second = bench
        .store
        .save_transport(&draft(OUT.0, OUT.1), None)
        .unwrap();
    let transports = bench.store.transports().unwrap();
    assert_eq!(
        links(&transports),
        [(first, None, None), (second, None, None)]
    );
    let there = &transports[1].there;
    assert_eq!(there.origin, "Ashford");
    assert_eq!(there.destination, "Fernhill");
    assert_eq!(there.itinerary.departure, OUT.0.parse().unwrap());
    assert_eq!(there.itinerary.legs.len(), 1);
    assert_eq!(there.itinerary.legs[0].line.as_deref(), Some("RE 9"));
    assert!(there.itinerary.legs[0].to.point.is_some());
    assert!(there.fetched_at > jiff::Timestamp::UNIX_EPOCH);
    assert_eq!(transports[1].kind(), TransportKind::OneWay);
}

#[test]
fn a_linked_save_takes_the_adventure_and_the_old_transport_stays_alone() {
    let bench = Bench::new();
    let id = bench.store.add_adventure("Ridge walk").unwrap();
    let first = bench
        .store
        .save_transport(&draft(OUT.0, OUT.1), Some(id))
        .unwrap();
    let second = bench
        .store
        .save_transport(&draft(LATER.0, LATER.1), Some(id))
        .unwrap();
    assert_eq!(
        links(&bench.store.transports().unwrap()),
        [(first, None, None), (second, Some(id), None)]
    );
    let error = bench
        .store
        .save_transport(&draft(OUT.0, OUT.1), Some(AdventureId(99)))
        .unwrap_err();
    assert!(format!("{error:#}").contains("adventure"), "{error:#}");
    assert_eq!(bench.count("transports"), 2);
    assert_eq!(bench.count("trips"), 2);
}

#[test]
fn a_way_back_replaces_the_old_one_and_a_missing_transport_is_an_error() {
    let bench = Bench::new();
    let id = bench
        .store
        .save_transport(&draft(OUT.0, OUT.1), None)
        .unwrap();
    bench
        .store
        .save_way_back(id, &draft(LATER.0, LATER.1))
        .unwrap();
    bench
        .store
        .save_way_back(id, &draft(BACK.0, BACK.1))
        .unwrap();
    let transports = bench.store.transports().unwrap();
    assert_eq!(links(&transports), [(id, None, Some(BACK.0.to_owned()))]);
    assert_eq!(transports[0].kind(), TransportKind::BackFromAnotherPlace);
    assert_eq!(bench.count("trips"), 2);
    let error = bench
        .store
        .save_way_back(TransportId(99), &draft(BACK.0, BACK.1))
        .unwrap_err();
    assert!(format!("{error:#}").contains("transport"), "{error:#}");
}

#[test]
fn a_link_takes_the_adventure_from_its_old_transport_and_an_unlink_keeps_the_transport() {
    let bench = Bench::new();
    let id = bench.store.add_adventure("Ridge walk").unwrap();
    let old = bench
        .store
        .save_transport(&draft(OUT.0, OUT.1), Some(id))
        .unwrap();
    let new = bench
        .store
        .save_transport(&draft(LATER.0, LATER.1), None)
        .unwrap();
    bench.store.link_transport(new, id).unwrap();
    assert_eq!(
        links(&bench.store.transports().unwrap()),
        [(old, None, None), (new, Some(id), None)]
    );
    bench.store.unlink_transport(new).unwrap();
    assert_eq!(
        links(&bench.store.transports().unwrap()),
        [(old, None, None), (new, None, None)]
    );
    assert!(bench.store.link_transport(TransportId(99), id).is_err());
    assert!(bench.store.link_transport(new, AdventureId(99)).is_err());
    assert!(bench.store.unlink_transport(TransportId(99)).is_err());
}

#[test]
fn a_removal_takes_both_ways_and_a_missing_transport_is_an_error() {
    let bench = Bench::new();
    let gone = bench
        .store
        .save_transport(&draft(OUT.0, OUT.1), None)
        .unwrap();
    bench
        .store
        .save_way_back(gone, &draft(BACK.0, BACK.1))
        .unwrap();
    let kept = bench
        .store
        .save_transport(&draft(LATER.0, LATER.1), None)
        .unwrap();
    bench.store.remove_transport(gone).unwrap();
    assert_eq!(
        links(&bench.store.transports().unwrap()),
        [(kept, None, None)]
    );
    assert_eq!(bench.count("trips"), 1);
    let error = bench.store.remove_transport(gone).unwrap_err();
    assert!(format!("{error:#}").contains("does not exist"), "{error:#}");
}

#[test]
fn the_removal_of_the_adventure_keeps_its_transport_without_the_link() {
    let bench = Bench::new();
    let id = bench.store.add_adventure("Ridge walk").unwrap();
    let transport = bench
        .store
        .save_transport(&draft(OUT.0, OUT.1), Some(id))
        .unwrap();
    bench
        .store
        .save_way_back(transport, &draft(BACK.0, BACK.1))
        .unwrap();
    bench.store.remove_adventure(id).unwrap();
    assert_eq!(
        links(&bench.store.transports().unwrap()),
        [(transport, None, Some(BACK.0.to_owned()))]
    );
}

#[test]
fn the_foreign_key_drops_the_link_when_an_adventure_goes_without_the_store() {
    let bench = Bench::new();
    let id = bench.store.add_adventure("Ridge walk").unwrap();
    let transport = bench
        .store
        .save_transport(&draft(OUT.0, OUT.1), Some(id))
        .unwrap();
    let connection = Connection::open(&bench.path).unwrap();
    connection
        .execute_batch("PRAGMA foreign_keys=ON; DELETE FROM adventures;")
        .unwrap();
    assert_eq!(
        links(&bench.store.transports().unwrap()),
        [(transport, None, None)]
    );
}

#[test]
fn the_tables_refuse_a_second_way_of_a_direction_and_a_second_transport_of_an_adventure() {
    let bench = Bench::new();
    let id = bench.store.add_adventure("Ridge walk").unwrap();
    bench
        .store
        .save_transport(&draft(OUT.0, OUT.1), Some(id))
        .unwrap();
    let connection = Connection::open(&bench.path).unwrap();
    let copy = "INSERT INTO trips (transport_id, direction, origin, destination, departure,
                    arrival, transfers, itinerary, fetched_at)
                SELECT transport_id, ?1, origin, destination, departure, arrival, transfers,
                    itinerary, fetched_at FROM trips";
    connection.execute(copy, ["outbound"]).unwrap_err();
    connection.execute(copy, [None::<String>]).unwrap_err();
    connection
        .execute("INSERT INTO transports (adventure_id) VALUES (?1)", [id.0])
        .unwrap_err();
}

#[test]
fn a_transport_without_a_way_there_is_an_error() {
    let bench = Bench::new();
    let id = bench
        .store
        .save_transport(&draft(OUT.0, OUT.1), None)
        .unwrap();
    bench
        .store
        .save_way_back(id, &draft(BACK.0, BACK.1))
        .unwrap();
    Connection::open(&bench.path)
        .unwrap()
        .execute("DELETE FROM trips WHERE direction = 'outbound'", [])
        .unwrap();
    let error = bench.store.transports().unwrap_err();
    assert!(format!("{error:#}").contains("no way there"), "{error:#}");
}

#[test]
fn a_stored_json_that_does_not_parse_gives_a_trip_without_legs() {
    let bench = Bench::new();
    let trip = draft(OUT.0, OUT.1);
    bench.store.save_transport(&trip, None).unwrap();
    let connection = Connection::open(&bench.path).unwrap();
    connection
        .execute("UPDATE trips SET itinerary = 'broken'", [])
        .unwrap();
    let transports = bench.store.transports().unwrap();
    assert!(transports[0].there.itinerary.legs.is_empty());
    assert_eq!(
        transports[0].there.itinerary.departure,
        trip.itinerary.departure
    );
    connection
        .execute("UPDATE trips SET departure = 'soon'", [])
        .unwrap();
    let error = bench.store.transports().unwrap_err();
    assert!(
        format!("{error:#}").contains("read the trip time soon"),
        "{error:#}"
    );
}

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
        .save_transport(&draft(OUT.0, OUT.1), Some(id))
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

#[test]
fn a_merge_keeps_the_transport_of_into_and_moves_the_one_of_from_only_without_it() {
    let bench = Bench::new();
    let from = bench.store.add_adventure("Ridge walk").unwrap();
    let into = bench.store.add_adventure("Ridge tour").unwrap();
    let kept = bench
        .store
        .save_transport(&draft(OUT.0, OUT.1), Some(into))
        .unwrap();
    let alone = bench
        .store
        .save_transport(&draft(LATER.0, LATER.1), Some(from))
        .unwrap();
    bench
        .store
        .merge_adventures(&super::merge::merge(from, into))
        .unwrap();
    assert_eq!(
        links(&bench.store.transports().unwrap()),
        [(kept, Some(into), None), (alone, None, None)]
    );
    let other = bench.store.add_adventure("Lake loop").unwrap();
    bench.store.link_transport(alone, other).unwrap();
    bench.store.unlink_transport(kept).unwrap();
    bench
        .store
        .merge_adventures(&super::merge::merge(other, into))
        .unwrap();
    assert_eq!(
        links(&bench.store.transports().unwrap()),
        [(kept, None, None), (alone, Some(into), None)]
    );
}

#[test]
fn a_stored_direction_that_is_unknown_is_an_error() {
    let bench = Bench::new();
    bench
        .store
        .save_transport(&draft(OUT.0, OUT.1), None)
        .unwrap();
    Connection::open(&bench.path)
        .unwrap()
        .execute_batch(
            "PRAGMA ignore_check_constraints = ON; UPDATE trips SET direction = 'sideways';",
        )
        .unwrap();
    let error = bench.store.transports().unwrap_err();
    assert!(
        format!("{error:#}").contains("unknown trip direction sideways"),
        "{error:#}"
    );
}
