//! The rules of the transport tables: the foreign key, the unique ways, the missing way there,
//! the stored JSON, the merge and the stored direction.

use rusqlite::Connection;

use super::Bench;
use super::trips::{BACK, LATER, OUT, draft, links};

#[test]
fn the_foreign_key_drops_the_link_when_an_adventure_goes_without_the_store() {
    let bench = Bench::new();
    let id = bench.store.add_adventure("Ridge walk").unwrap();
    let transport = bench
        .store
        .save_transport(&draft(OUT.0, OUT.1), Some(id.into()))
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
        .save_transport(&draft(OUT.0, OUT.1), Some(id.into()))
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
fn a_merge_keeps_the_transport_of_into_and_moves_the_one_of_from_only_without_it() {
    let bench = Bench::new();
    let from = bench.store.add_adventure("Ridge walk").unwrap();
    let into = bench.store.add_adventure("Ridge tour").unwrap();
    let kept = bench
        .store
        .save_transport(&draft(OUT.0, OUT.1), Some(into.into()))
        .unwrap();
    let alone = bench
        .store
        .save_transport(&draft(LATER.0, LATER.1), Some(from.into()))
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
