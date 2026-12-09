//! The transports of the Transport tab: the save of a way there alone or with a link, the save of
//! a way back, the link and its removal, and the removal of a transport and of an adventure.

use super::Bench;
use crate::model::{
    AdventureId, Itinerary, Leg, Neighbours, TransitStop, Transport, TransportId, TransportKind,
    TripDraft,
};
use crate::store::Shown;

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
pub(super) fn draft(departure: &str, arrival: &str) -> TripDraft {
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
        neighbours: Neighbours::default(),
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
pub(super) type Link = (TransportId, Option<AdventureId>, Option<String>);

/// The id, the adventure and the departure of the way back of each stored transport.
pub(super) fn links(transports: &[Transport]) -> Vec<Link> {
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

pub(super) const OUT: (&str, &str) = ("2026-05-18T05:12:00Z", "2026-05-18T07:12:00Z");
pub(super) const LATER: (&str, &str) = ("2026-05-18T09:12:00Z", "2026-05-18T11:12:00Z");
pub(super) const BACK: (&str, &str) = ("2026-05-20T15:12:00Z", "2026-05-20T17:12:00Z");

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
    assert_eq!(there.neighbours, Neighbours::default());
}

#[test]
fn a_way_keeps_the_connections_before_and_after_it() {
    let bench = Bench::new();
    let mut way = draft(OUT.0, OUT.1);
    way.neighbours = Neighbours {
        earlier: Some(draft(BACK.0, BACK.1).json),
        later: Some(draft(LATER.0, LATER.1).json),
    };
    bench.store.save_transport(&way, None).unwrap();
    let transports = bench.store.transports().unwrap();
    let neighbours = &transports[0].there.neighbours;
    let departure = |itinerary: &Option<Itinerary>| itinerary.as_ref().unwrap().departure;
    assert_eq!(departure(&neighbours.earlier), BACK.0.parse().unwrap());
    assert_eq!(departure(&neighbours.later), LATER.0.parse().unwrap());
    assert_eq!(neighbours.later.as_ref().unwrap().legs.len(), 1);
    // A neighbour whose JSON does not read is gone, and the way stays.
    let mut broken = draft(BACK.0, BACK.1);
    broken.neighbours.earlier = Some("{".to_owned());
    bench.store.save_transport(&broken, None).unwrap();
    let transports = bench.store.transports().unwrap();
    assert_eq!(transports[1].there.neighbours, Neighbours::default());
}

#[test]
fn a_linked_save_takes_the_adventure_and_the_old_transport_stays_alone() {
    let bench = Bench::new();
    let id = bench.store.add_adventure("Ridge walk").unwrap();
    let first = bench
        .store
        .save_transport(&draft(OUT.0, OUT.1), Some(id.into()))
        .unwrap();
    let second = bench
        .store
        .save_transport(&draft(LATER.0, LATER.1), Some(id.into()))
        .unwrap();
    assert_eq!(
        links(&bench.store.transports().unwrap()),
        [(first, None, None), (second, Some(id), None)]
    );
    let error = bench
        .store
        .save_transport(&draft(OUT.0, OUT.1), Some(AdventureId(99).into()))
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
        .save_transport(&draft(OUT.0, OUT.1), Some(id.into()))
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
    // An adventure with another name than the shown one refuses, because SQLite reuses ids.
    let other = Shown {
        id,
        name: Some("Lake walk".to_owned()),
    };
    assert!(bench.store.link_transport(new, other.clone()).is_err());
    let draft = draft(OUT.0, OUT.1);
    bench.store.save_transport(&draft, Some(other)).unwrap_err();
    assert_eq!(
        links(&bench.store.transports().unwrap()),
        [(old, None, None), (new, None, None)]
    );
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
        .save_transport(&draft(OUT.0, OUT.1), Some(id.into()))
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
