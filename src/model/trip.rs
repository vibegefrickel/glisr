//! The trips of the Transport tab: a journey by public transport to the start of a track or from
//! its end. Transitous gives the itineraries.

use jiff::{SignedDuration, Timestamp};

use super::AdventureId;

/// An adventure has at most one trip of each direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Direction {
    /// From home to the start point of the track.
    Outbound,
    /// From the end point of the track to home.
    Return,
}

impl Direction {
    /// Both directions, the outbound trip first.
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
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TransitStop {
    pub(crate) name: String,
    /// The platform or the bay, if the timetable has one.
    pub(crate) platform: Option<String>,
}

/// One leg of an itinerary: a walk or a ride with one vehicle.
#[derive(Debug, Clone, PartialEq, Eq)]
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
        minutes_between(self.departure, self.arrival)
    }
}

/// The whole minutes from `start` to `end`, rounded up.
pub(crate) fn minutes_between(start: Timestamp, end: Timestamp) -> i64 {
    let seconds = start.duration_until(end).as_secs().max(0);
    (seconds + 59) / 60
}

/// One connection from a place to a place.
#[derive(Debug, Clone, PartialEq, Eq)]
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
pub(crate) struct TripId(pub(crate) i64);

/// The link of a saved transport to an adventure: its outbound trip or its return trip. An
/// adventure has at most one transport of each direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Attachment {
    pub(crate) adventure: AdventureId,
    pub(crate) direction: Direction,
}

/// A picked itinerary before the store writes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TripDraft {
    /// The name of the place at the start, as the search typed it.
    pub(crate) origin: String,
    pub(crate) destination: String,
    pub(crate) itinerary: Itinerary,
    /// The itinerary of Transitous as the received JSON. The store keeps it as it is.
    pub(crate) json: String,
}

/// A saved transport. It stands alone and links to at most one adventure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Trip {
    pub(crate) id: TripId,
    /// `None` for a transport without an adventure.
    pub(crate) attachment: Option<Attachment>,
    pub(crate) origin: String,
    pub(crate) destination: String,
    /// The legs are empty when the stored JSON does not parse.
    pub(crate) itinerary: Itinerary,
    pub(crate) fetched_at: Timestamp,
}

impl Trip {
    /// The adventure of the transport, if it has one.
    pub(crate) fn adventure(&self) -> Option<AdventureId> {
        self.attachment.map(|attachment| attachment.adventure)
    }

    /// `true` for the transport of `direction` of the adventure `adventure`.
    pub(crate) fn is_attached(&self, adventure: AdventureId, direction: Direction) -> bool {
        self.attachment
            == Some(Attachment {
                adventure,
                direction,
            })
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
}
