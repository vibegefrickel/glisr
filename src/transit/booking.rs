//! The URLs of `od` and `ol`, and the rides that the Deutschlandticket covers. Pure.
//!
//! bahn.de reads a prefilled search from the fragment of `/buchung/fahrplan/suche`. `soid` and
//! `zoid` take `O=<name>`, and bahn.de finds the station by its name. `hd` is the local time,
//! and `hza=D` searches by the departure. `r` is the traveller: the type 13 (27 to 64 years),
//! the discount and its class, and the count. The discounts are the ids of
//! `bahn.de/web/api/angebote/stammdaten`: 16 none, 17 BahnCard 25, 23 BahnCard 50, 24
//! BahnCard 100 (2026-12-09). `dltv=true` says that the traveller holds a Deutschlandticket,
//! and `d=false` allows connections with transfers. l.de has no known format for a prefilled
//! trip, so `ol` opens the page of the trip planner.

use jiff::tz::TimeZone;

use crate::{
    areas::germany,
    config::TransportConfig,
    http::uri_encoded,
    model::{Itinerary, Leg},
};

/// The search of bahn.de without a trip.
pub(crate) const BAHN_SEARCH: &str = "https://www.bahn.de/buchung/fahrplan/suche";
/// The page of the LVB with the trip planner of Leipzig.
pub(crate) const LDE_PLANNER: &str = "https://www.l.de/verkehrsbetriebe/fahren/";

/// The modes of MOTIS that run on rails of the DB network. bahn.de sells their tickets.
const RAIL_MODES: [&str; 7] = [
    "HIGHSPEED_RAIL",
    "LONG_DISTANCE",
    "NIGHT_RAIL",
    "REGIONAL_FAST_RAIL",
    "REGIONAL_RAIL",
    "SUBURBAN",
    "RAIL",
];

/// The modes of MOTIS that the Deutschlandticket covers: the local and the regional transport.
/// It does not cover `HIGHSPEED_RAIL` (ICE), `LONG_DISTANCE` (IC, EC, FlixTrain), `NIGHT_RAIL`,
/// `COACH` (FlixBus) and `AIRPLANE`. shortcut: the mode is not the tariff, so a few IC lines that
/// take the ticket count as not covered.
const DEUTSCHLANDTICKET_MODES: [&str; 12] = [
    "REGIONAL_RAIL",
    "REGIONAL_FAST_RAIL",
    "SUBURBAN",
    "METRO",
    "SUBWAY",
    "TRAM",
    "BUS",
    "FERRY",
    "FUNICULAR",
    "AERIAL_LIFT",
    "AREAL_LIFT",
    "CABLE_CAR",
];

/// `true` for a ride with a stop far abroad, where the Deutschlandticket mostly does not hold.
pub(crate) fn abroad(leg: &Leg) -> bool {
    !leg.is_walk()
        && [leg.from.point, leg.to.point]
            .into_iter()
            .flatten()
            .any(germany::far_abroad)
}

/// `true` when the Deutschlandticket covers every ride of `itinerary`: a mode of the local or
/// the regional transport, and no stop abroad. A trip of walks only needs no ticket.
pub(crate) fn deutschlandticket(itinerary: &Itinerary) -> bool {
    let mut rides = itinerary.rides().peekable();
    rides.peek().is_some()
        && rides.all(|leg| DEUTSCHLANDTICKET_MODES.contains(&leg.mode.as_str()) && !abroad(leg))
}

/// The traveller of the bahn.de link: one person of 27 to 64 years with the BahnCard of
/// `fares` in the 2nd class.
const fn traveller(fares: TransportConfig) -> &'static str {
    match fares.bahncard {
        25 => "13:17:KLASSE_2:1",
        50 => "13:23:KLASSE_2:1",
        100 => "13:24:KLASSE_2:1",
        _ => "13:16:KLASSENLOS:1",
    }
}

/// `od`: the search of bahn.de from the first train to the end of the last train, at the
/// departure of the first train. Without a train, the rides of the trip count. A trip of walks
/// only opens the empty search.
pub(crate) fn bahn_url(itinerary: &Itinerary, fares: TransportConfig) -> String {
    let rails: Vec<&Leg> = itinerary
        .rides()
        .filter(|leg| RAIL_MODES.contains(&leg.mode.as_str()))
        .collect();
    let legs = if rails.is_empty() {
        itinerary.rides().collect()
    } else {
        rails
    };
    let (Some(first), Some(last)) = (legs.first(), legs.last()) else {
        return BAHN_SEARCH.to_owned();
    };
    let origin = &first.from.name;
    let destination = &last.to.name;
    // bahn.de reads `hd` as German time. The zone files of macOS hold Europe/Berlin.
    let german = TimeZone::get("Europe/Berlin").unwrap_or_else(|error| {
        tracing::warn!(%error, "no zone Europe/Berlin: the bahn.de link departs in UTC");
        TimeZone::UTC
    });
    let departure = first
        .departure
        .to_zoned_datetime(german)
        .strftime("%Y-%m-%dT%H:%M:%S");
    format!(
        "{BAHN_SEARCH}#sts=true&so={}&zo={}&kl=2&r={}&soid={}&zoid={}\
         &sot=ST&zot=ST&hd={departure}&hza=D&ar=false&s=true&d=false&hz=%5B%5D&fm=false&bp=false\
         &dltv={}",
        uri_encoded(origin),
        uri_encoded(destination),
        traveller(fares),
        uri_encoded(&format!("O={origin}")),
        uri_encoded(&format!("O={destination}")),
        fares.deutschlandticket,
    )
}

#[cfg(test)]
mod tests {
    use jiff::Timestamp;

    use super::*;
    use crate::model::{Coordinate, TransitStop};

    fn at(text: &str) -> Timestamp {
        text.parse().unwrap()
    }

    fn leg(mode: &str, from: &str, to: &str, departure: &str) -> Leg {
        let stop = |name: &str| TransitStop {
            name: name.to_owned(),
            platform: None,
            point: None,
        };
        Leg {
            mode: mode.to_owned(),
            line: None,
            from: stop(from),
            to: stop(to),
            departure: at(departure),
            arrival: at(departure),
        }
    }

    fn itinerary(legs: Vec<Leg>) -> Itinerary {
        Itinerary {
            departure: at("2026-05-18T04:00:00Z"),
            arrival: at("2026-05-18T08:00:00Z"),
            transfers: 0,
            legs,
        }
    }

    #[test]
    fn the_deutschlandticket_covers_local_and_regional_rides_in_germany_only() {
        let at_place = |mode: &str, from: (f64, f64), to: (f64, f64)| {
            let mut ride = leg(mode, "A", "B", "2026-05-18T05:00:00Z");
            let point = |(latitude, longitude)| {
                Some(Coordinate {
                    latitude,
                    longitude,
                })
            };
            ride.from.point = point(from);
            ride.to.point = point(to);
            ride
        };
        let (leipzig, jena) = ((51.345, 12.382), (50.924, 11.587));
        let (goerlitz, praha) = ((51.147, 14.975), (50.083, 14.435));
        let regional = itinerary(vec![
            at_place("SUBURBAN", leipzig, leipzig),
            at_place("REGIONAL_RAIL", leipzig, jena),
        ]);
        assert!(deutschlandticket(&regional));
        assert!(!deutschlandticket(&itinerary(vec![at_place(
            "HIGHSPEED_RAIL",
            leipzig,
            jena
        )])));
        // Görlitz lies at the border and counts as Germany, Praha is abroad.
        let border = at_place("REGIONAL_RAIL", leipzig, goerlitz);
        assert!(!abroad(&border) && deutschlandticket(&itinerary(vec![border])));
        let prague = at_place("REGIONAL_RAIL", goerlitz, praha);
        assert!(abroad(&prague));
        assert!(!deutschlandticket(&itinerary(vec![prague])));
        // A walk is never abroad, and a trip of walks only needs no ticket.
        let walk = at_place("WALK", praha, praha);
        assert!(!abroad(&walk));
        assert!(!deutschlandticket(&itinerary(vec![walk])));
    }

    #[test]
    fn the_departure_is_german_time() {
        let trip = itinerary(vec![leg(
            "HIGHSPEED_RAIL",
            "Ashford Hbf",
            "Brookmere Hbf",
            "2026-07-01T07:12:00Z",
        )]);
        let url = bahn_url(&trip, TransportConfig::default());
        assert!(url.contains("hd=2026-07-01T09:12:00&"), "{url}");
    }

    #[test]
    fn bahn_de_gets_the_trains_by_name_and_the_local_departure() {
        let trip = itinerary(vec![
            leg(
                "WALK",
                "START",
                "Ashford, Mill Lane",
                "2026-05-18T04:00:00Z",
            ),
            leg(
                "TRAM",
                "Ashford, Mill Lane",
                "Ashford Hbf",
                "2026-05-18T04:10:00Z",
            ),
            leg(
                "HIGHSPEED_RAIL",
                "Ashford Hbf",
                "Brookmere Hbf",
                "2026-05-18T04:31:00Z",
            ),
            leg(
                "REGIONAL_RAIL",
                "Brookmere Hbf",
                "Fernhill (Thür)",
                "2026-05-18T06:02:00Z",
            ),
            leg(
                "BUS",
                "Fernhill (Thür)",
                "Fernhill, Ost",
                "2026-05-18T07:00:00Z",
            ),
        ]);
        let url = bahn_url(&trip, TransportConfig::default());
        assert_eq!(
            url,
            "https://www.bahn.de/buchung/fahrplan/suche#sts=true&so=Ashford%20Hbf\
             &zo=Fernhill%20%28Th%C3%BCr%29&kl=2&r=13:16:KLASSENLOS:1\
             &soid=O%3DAshford%20Hbf&zoid=O%3DFernhill%20%28Th%C3%BCr%29&sot=ST&zot=ST\
             &hd=2026-05-18T06:31:00&hza=D&ar=false&s=true&d=false&hz=%5B%5D&fm=false&bp=false\
             &dltv=false"
        );
        // A BahnCard 50 and a Deutschlandticket go into the traveller and `dltv`.
        let fares = TransportConfig {
            bahncard: 50,
            deutschlandticket: true,
        };
        let url = bahn_url(&trip, fares);
        assert!(url.contains("&r=13:23:KLASSE_2:1&"), "{url}");
        assert!(url.ends_with("&dltv=true"), "{url}");
        for (bahncard, code) in [(25, "13:17:KLASSE_2:1"), (100, "13:24:KLASSE_2:1")] {
            let fares = TransportConfig { bahncard, ..fares };
            assert!(bahn_url(&trip, fares).contains(code));
        }
    }

    #[test]
    fn without_a_train_the_rides_count_and_without_a_ride_the_search_is_empty() {
        let trip = itinerary(vec![
            leg(
                "TRAM",
                "Ashford, Mill Lane",
                "Ashford, Market",
                "2026-05-18T04:10:00Z",
            ),
            leg("WALK", "Ashford, Market", "END", "2026-05-18T04:30:00Z"),
        ]);
        let url = bahn_url(&trip, TransportConfig::default());
        assert!(
            url.contains("so=Ashford%2C%20Mill%20Lane&zo=Ashford%2C%20Market"),
            "{url}"
        );
        assert!(url.contains("hd=2026-05-18T06:10:00&hza=D"), "{url}");
        let walk = itinerary(vec![leg("WALK", "START", "END", "2026-05-18T04:10:00Z")]);
        assert_eq!(bahn_url(&walk, TransportConfig::default()), BAHN_SEARCH);
    }

    #[test]
    fn the_encoding_keeps_only_the_unreserved_characters() {
        assert_eq!(uri_encoded("a-Z_0.9~"), "a-Z_0.9~");
        assert_eq!(uri_encoded("O=a b/ä"), "O%3Da%20b%2F%C3%A4");
        assert!(LDE_PLANNER.starts_with("https://www.l.de/"));
    }
}
