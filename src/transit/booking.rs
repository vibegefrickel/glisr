//! The URLs of `od` and `ol`. Pure.
//!
//! bahn.de reads a prefilled search from the fragment of `/buchung/fahrplan/suche`. `soid` and
//! `zoid` take `O=<name>`, and bahn.de finds the station by its name. `hd` is the local time,
//! and `hza=D` searches by the departure. l.de has no known format for a prefilled trip, so `ol`
//! opens the page of the trip planner.

use jiff::tz::TimeZone;

use crate::model::{Itinerary, Leg};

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

/// `od`: the search of bahn.de from the first train to the end of the last train, at the
/// departure of the first train. Without a train, the rides of the trip count. A trip of walks
/// only opens the empty search.
pub(crate) fn bahn_url(itinerary: &Itinerary, zone: &TimeZone) -> String {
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
    // bahn.de reads `hd` as German time; `zone` is the fallback when the zone database lacks it.
    let german = TimeZone::get("Europe/Berlin").unwrap_or_else(|_| zone.clone());
    let departure = first
        .departure
        .to_zoned_datetime(german)
        .strftime("%Y-%m-%dT%H:%M:%S");
    format!(
        "{BAHN_SEARCH}#sts=true&so={}&zo={}&kl=2&r=13:16:KLASSENLOS:1&soid={}&zoid={}\
         &sot=ST&zot=ST&hd={departure}&hza=D&ar=false&s=true&d=false&hz=%5B%5D&fm=false&bp=false",
        encode(origin),
        encode(destination),
        encode(&format!("O={origin}")),
        encode(&format!("O={destination}")),
    )
}

/// Percent-encodes every byte outside the unreserved characters of RFC 3986.
fn encode(text: &str) -> String {
    let mut encoded = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            encoded.push(char::from(byte));
        } else {
            let digit = |value: u8| {
                char::from_digit(u32::from(value), 16)
                    .unwrap_or('0')
                    .to_ascii_uppercase()
            };
            encoded.push('%');
            encoded.push(digit(byte >> 4));
            encoded.push(digit(byte & 0x0F));
        }
    }
    encoded
}

#[cfg(test)]
mod tests {
    use jiff::Timestamp;

    use super::*;
    use crate::model::TransitStop;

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

    fn berlin() -> TimeZone {
        TimeZone::get("Europe/Berlin").unwrap()
    }

    #[test]
    fn the_departure_is_german_time_whatever_zone_the_caller_passes() {
        let trip = itinerary(vec![leg(
            "HIGHSPEED_RAIL",
            "Ashford Hbf",
            "Brookmere Hbf",
            "2026-07-01T07:12:00Z",
        )]);
        let url = bahn_url(&trip, &TimeZone::get("America/New_York").unwrap());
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
        let url = bahn_url(&trip, &berlin());
        assert_eq!(
            url,
            "https://www.bahn.de/buchung/fahrplan/suche#sts=true&so=Ashford%20Hbf\
             &zo=Fernhill%20%28Th%C3%BCr%29&kl=2&r=13:16:KLASSENLOS:1\
             &soid=O%3DAshford%20Hbf&zoid=O%3DFernhill%20%28Th%C3%BCr%29&sot=ST&zot=ST\
             &hd=2026-05-18T06:31:00&hza=D&ar=false&s=true&d=false&hz=%5B%5D&fm=false&bp=false"
        );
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
        let url = bahn_url(&trip, &TimeZone::UTC);
        assert!(
            url.contains("so=Ashford%2C%20Mill%20Lane&zo=Ashford%2C%20Market"),
            "{url}"
        );
        assert!(url.contains("hd=2026-05-18T06:10:00&hza=D"), "{url}");
        let walk = itinerary(vec![leg("WALK", "START", "END", "2026-05-18T04:10:00Z")]);
        assert_eq!(bahn_url(&walk, &TimeZone::UTC), BAHN_SEARCH);
    }

    #[test]
    fn the_encoding_keeps_only_the_unreserved_characters() {
        assert_eq!(encode("a-Z_0.9~"), "a-Z_0.9~");
        assert_eq!(encode("O=a b/ä"), "O%3Da%20b%2F%C3%A4");
        assert!(LDE_PLANNER.starts_with("https://www.l.de/"));
    }
}
