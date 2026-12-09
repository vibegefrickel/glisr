//! The transports of the Transport tab: the way there by public transport and an optional way
//! back. Transitous gives the itineraries.

use jiff::{SignedDuration, Timestamp};

use super::{AdventureId, Coordinate};

/// The two ways of a transport.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Direction {
    /// The way there, to the start of the track.
    Outbound,
    /// The way back, from the end of the track.
    Return,
}

impl Direction {
    /// Both ways, the way there first.
    pub(crate) const ALL: [Self; 2] = [Self::Outbound, Self::Return];

    /// The text in the column `trips.direction`.
    pub(crate) const fn key(self) -> &'static str {
        match self {
            Self::Outbound => "outbound",
            Self::Return => "return",
        }
    }

    /// Reads the column `trips.direction`. The CHECK of the table allows no other text.
    pub(crate) fn from_key(key: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|direction| direction.key() == key)
    }
}

/// The stop at one end of a leg.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TransitStop {
    pub(crate) name: String,
    /// The platform or the bay, if the timetable has one.
    pub(crate) platform: Option<String>,
    /// The place of the stop, so `R` starts the way back where the way there ends.
    pub(crate) point: Option<Coordinate>,
}

/// One leg of an itinerary: a walk or a ride with one vehicle.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Leg {
    /// The mode of MOTIS as received: `WALK`, `TRAM`, `BUS`, `REGIONAL_RAIL` and others.
    pub(crate) mode: String,
    /// The name of the line, for example `ICE 699`, `RE 16` or `11`. A walk has none.
    pub(crate) line: Option<String>,
    pub(crate) from: TransitStop,
    pub(crate) to: TransitStop,
    pub(crate) departure: Timestamp,
    pub(crate) arrival: Timestamp,
}

impl Leg {
    /// A walk shows its minutes instead of a line.
    pub(crate) fn is_walk(&self) -> bool {
        self.mode == "WALK"
    }

    /// The whole minutes of the leg, rounded up, so a short walk never shows 0 minutes.
    pub(crate) fn minutes(&self) -> i64 {
        let seconds = self.departure.duration_until(self.arrival).as_secs().max(0);
        (seconds + 59) / 60
    }
}

/// One connection from a place to a place.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Itinerary {
    pub(crate) departure: Timestamp,
    pub(crate) arrival: Timestamp,
    pub(crate) transfers: u32,
    pub(crate) legs: Vec<Leg>,
}

impl Itinerary {
    /// The time from the departure to the arrival.
    pub(crate) fn duration(&self) -> SignedDuration {
        self.departure.duration_until(self.arrival)
    }

    /// The legs with a vehicle, without the walks.
    pub(crate) fn rides(&self) -> impl Iterator<Item = &Leg> {
        self.legs.iter().filter(|leg| !leg.is_walk())
    }
}

/// The id of a saved transport, the row id of SQLite.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct TransportId(pub(crate) i64);

/// Where `a` saves a result of a search that `gt` or `R` filled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Way {
    /// The way there of a new transport of the adventure.
    There(AdventureId),
    /// The way back of the saved transport.
    Back(TransportId),
}

/// The connection before and the connection after a picked one, for the case that the picked
/// one leaves without the traveller or drops out (the maintainer, 2026-12-09).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Neighbours<T> {
    pub(crate) earlier: Option<T>,
    pub(crate) later: Option<T>,
}

impl<T> Default for Neighbours<T> {
    fn default() -> Self {
        Self {
            earlier: None,
            later: None,
        }
    }
}

/// A picked itinerary before the store writes it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TripDraft {
    /// The name of the place at the start, as the search typed it.
    pub(crate) origin: String,
    pub(crate) destination: String,
    pub(crate) itinerary: Itinerary,
    /// The itinerary of Transitous as the received JSON. The store keeps it as it is.
    pub(crate) json: String,
    /// The JSON of the connections before and after it in the search.
    pub(crate) neighbours: Neighbours<String>,
}

/// One way of a saved transport.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Trip {
    pub(crate) origin: String,
    pub(crate) destination: String,
    /// When the stored JSON does not parse, the legs are empty.
    pub(crate) itinerary: Itinerary,
    pub(crate) fetched_at: Timestamp,
    /// The connections before and after it. A neighbour whose JSON does not parse is `None`.
    pub(crate) neighbours: Neighbours<Itinerary>,
}

impl Trip {
    /// The stop where the way ends: the end of its last ride, else its destination.
    fn last_stop(&self) -> &str {
        self.itinerary
            .rides()
            .last()
            .map_or(&self.destination, |ride| &ride.to.name)
    }

    /// The stop where the way starts: the start of its first ride, else its origin.
    fn first_stop(&self) -> &str {
        self.itinerary
            .rides()
            .next()
            .map_or(&self.origin, |ride| &ride.from.name)
    }
}

/// What the two ways of a transport make. glisr stores no kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TransportKind {
    /// No way back.
    OneWay,
    /// The way back starts at the stop where the way there ends.
    ThereAndBack,
    /// The way back starts at another stop. The hike or the ride connects the two stops.
    BackFromAnotherPlace,
}

/// A saved transport: the way there and an optional way back. It links to at most one
/// adventure, and an adventure has at most one transport.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Transport {
    pub(crate) id: TransportId,
    pub(crate) adventure: Option<AdventureId>,
    pub(crate) there: Trip,
    pub(crate) back: Option<Trip>,
}

impl Transport {
    /// The way of `direction`, if the transport has it.
    pub(crate) const fn way(&self, direction: Direction) -> Option<&Trip> {
        match direction {
            Direction::Outbound => Some(&self.there),
            Direction::Return => self.back.as_ref(),
        }
    }

    /// The kind follows from the stops where the way there ends and the way back starts.
    pub(crate) fn kind(&self) -> TransportKind {
        match self.gap() {
            None if self.back.is_none() => TransportKind::OneWay,
            None => TransportKind::ThereAndBack,
            Some(_) => TransportKind::BackFromAnotherPlace,
        }
    }

    /// The stop where the way there ends and the stop where the way back starts, when they
    /// differ: the part that the track covers.
    pub(crate) fn gap(&self) -> Option<(&str, &str)> {
        let back = self.back.as_ref()?;
        let (end, start) = (self.there.last_stop(), back.first_stop());
        (end != start).then_some((end, start))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> Timestamp {
        text.parse().unwrap()
    }

    fn leg(mode: &str, departure: &str, arrival: &str) -> Leg {
        let stop = |name: &str| TransitStop {
            name: name.to_owned(),
            platform: None,
            point: None,
        };
        Leg {
            mode: mode.to_owned(),
            line: None,
            from: stop("Ashford"),
            to: stop("Brookmere"),
            departure: at(departure),
            arrival: at(arrival),
        }
    }

    #[test]
    fn a_direction_reads_its_own_key() {
        for direction in Direction::ALL {
            assert_eq!(Direction::from_key(direction.key()), Some(direction));
        }
        assert_eq!(Direction::from_key("sideways"), None);
    }

    #[test]
    fn a_leg_rounds_its_minutes_up_and_knows_a_walk() {
        let walk = leg("WALK", "2026-05-18T05:00:00Z", "2026-05-18T05:04:10Z");
        assert!(walk.is_walk());
        assert_eq!(walk.minutes(), 5);
        let tram = leg("TRAM", "2026-05-18T05:05:00Z", "2026-05-18T05:20:00Z");
        assert!(!tram.is_walk());
        assert_eq!(tram.minutes(), 15);
        let backwards = leg("BUS", "2026-05-18T05:05:00Z", "2026-05-18T05:00:00Z");
        assert_eq!(backwards.minutes(), 0);
    }

    #[test]
    fn an_itinerary_gives_its_duration_and_its_rides() {
        let itinerary = Itinerary {
            departure: at("2026-05-18T05:00:00Z"),
            arrival: at("2026-05-18T07:30:00Z"),
            transfers: 0,
            legs: vec![
                leg("WALK", "2026-05-18T05:00:00Z", "2026-05-18T05:05:00Z"),
                leg(
                    "REGIONAL_RAIL",
                    "2026-05-18T05:05:00Z",
                    "2026-05-18T07:30:00Z",
                ),
            ],
        };
        assert_eq!(itinerary.duration(), SignedDuration::from_mins(150));
        let modes: Vec<&str> = itinerary.rides().map(|leg| leg.mode.as_str()).collect();
        assert_eq!(modes, ["REGIONAL_RAIL"]);
    }

    /// A way from `origin` to `destination` with a walk, then a ride from `on` to `off`.
    fn way(origin: &str, destination: &str, ride: Option<(&str, &str)>) -> Trip {
        let mut legs = vec![leg("WALK", "2026-05-18T05:00:00Z", "2026-05-18T05:05:00Z")];
        if let Some((on, off)) = ride {
            let mut train = leg(
                "REGIONAL_RAIL",
                "2026-05-18T05:05:00Z",
                "2026-05-18T06:00:00Z",
            );
            on.clone_into(&mut train.from.name);
            off.clone_into(&mut train.to.name);
            legs.push(train);
        }
        Trip {
            neighbours: Neighbours::default(),
            origin: origin.to_owned(),
            destination: destination.to_owned(),
            itinerary: Itinerary {
                departure: at("2026-05-18T05:00:00Z"),
                arrival: at("2026-05-18T06:00:00Z"),
                transfers: 0,
                legs,
            },
            fetched_at: at("2026-05-01T10:00:00Z"),
        }
    }

    fn transport(there: Trip, back: Option<Trip>) -> Transport {
        Transport {
            id: TransportId(1),
            adventure: None,
            there,
            back,
        }
    }

    #[test]
    fn the_stops_between_the_two_ways_give_the_kind() {
        let there = way("Ashford", "Fernhill", Some(("Ashford Hbf", "Fernhill Bf")));
        let one_way = transport(there.clone(), None);
        assert_eq!(one_way.kind(), TransportKind::OneWay);
        assert_eq!(one_way.gap(), None);
        assert_eq!(one_way.way(Direction::Return), None);
        let same_stop = way("Fernhill", "Ashford", Some(("Fernhill Bf", "Ashford Hbf")));
        let round = transport(there.clone(), Some(same_stop));
        assert_eq!(round.kind(), TransportKind::ThereAndBack);
        assert_eq!(round.way(Direction::Outbound), Some(&there));
        let other_stop = way("Glenwood", "Ashford", Some(("Glenwood Bf", "Ashford Hbf")));
        let traverse = transport(there, Some(other_stop));
        assert_eq!(traverse.kind(), TransportKind::BackFromAnotherPlace);
        assert_eq!(traverse.gap(), Some(("Fernhill Bf", "Glenwood Bf")));
    }

    #[test]
    fn a_way_without_a_ride_counts_its_place_names() {
        let there = way("Ashford", "Fernhill", None);
        let walk_back = way("Fernhill", "Ashford", None);
        assert_eq!(
            transport(there.clone(), Some(walk_back)).kind(),
            TransportKind::ThereAndBack
        );
        let ride_back = way("Glenwood", "Ashford", Some(("Fernhill", "Ashford Hbf")));
        assert_eq!(
            transport(there.clone(), Some(ride_back)).kind(),
            TransportKind::ThereAndBack
        );
        let elsewhere = way("Glenwood", "Ashford", None);
        assert_eq!(
            transport(there, Some(elsewhere)).gap(),
            Some(("Fernhill", "Glenwood"))
        );
    }
}
