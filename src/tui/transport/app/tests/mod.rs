//! The tests of the state of the Transport tab, and the invented home, app, transports and
//! itinerary that the draw tests share. The adventures come from the tests of the Routes tab.

mod form;
mod list;
mod open;
mod places;
mod results;
mod saved;

use super::*;
use crate::{
    model::{Direction, Itinerary, Leg, TransitStop},
    tui::routes::app::tests::adventures,
};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

pub(crate) fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

/// The time of every test app: noon on 10 May 2026, before the trips of Ridge Trail.
pub(crate) fn noon() -> Timestamp {
    at("2026-05-10T12:00:00Z")
}

/// A starred place, home.
pub(crate) fn home() -> Place {
    Place {
        latitude: 51.34,
        longitude: 12.37,
        name: Some("Ashford, Example County".to_owned()),
        country: None,
        starred: true,
    }
}

/// A place of the Weather tab without a star.
pub(crate) fn brookmere() -> Place {
    Place {
        latitude: 50.5,
        longitude: 11.5,
        name: Some("Brookmere".to_owned()),
        country: None,
        starred: false,
    }
}

/// The app in UTC at noon on 10 May 2026 on the invented adventures, with home and Brookmere,
/// and without a saved transport.
pub(crate) fn bare_app() -> App {
    let mut app = App::new(adventures(), Layout::Maximal, TimeZone::UTC);
    app.clock = noon;
    app.places = vec![brookmere(), home()];
    app
}

/// An itinerary of one ride at `departure`.
pub(crate) fn itinerary(departure: &str, arrival: &str) -> Itinerary {
    let stop = |name: &str| TransitStop {
        name: name.to_owned(),
        platform: None,
    };
    Itinerary {
        departure: at(departure),
        arrival: at(arrival),
        transfers: 0,
        legs: vec![Leg {
            mode: "REGIONAL_RAIL".to_owned(),
            line: Some("RE 9".to_owned()),
            from: stop("Ashford Hbf"),
            to: stop("Fernhill"),
            departure: at(departure),
            arrival: at(arrival),
        }],
    }
}

/// A saved transport `id` at `departure`, linked to `attachment`.
pub(crate) fn trip(id: i64, departure: &str, attachment: Option<Attachment>) -> Trip {
    let arrival = (at(departure) + jiff::SignedDuration::from_mins(108)).to_string();
    Trip {
        id: TripId(id),
        attachment,
        origin: "Ashford".to_owned(),
        destination: format!("Stop {id}"),
        itinerary: itinerary(departure, &arrival),
        fetched_at: at("2026-05-01T10:00:00Z"),
    }
}

/// The link of a direction of an adventure.
pub(crate) const fn link(adventure: i64, direction: Direction) -> Attachment {
    Attachment {
        adventure: AdventureId(adventure),
        direction,
    }
}

/// The transport of `direction` of Ridge Trail, for the Routes header.
pub(crate) fn ridge_trip(direction: Direction) -> Trip {
    let departure = match direction {
        Direction::Outbound => "2026-05-18T06:12:00Z",
        Direction::Return => "2026-05-20T15:00:00Z",
    };
    Trip {
        destination: "Example Village".to_owned(),
        ..trip(1, departure, Some(link(1, direction)))
    }
}

/// The bare app with five transports: the outbound trip and the return trip of Ridge Trail, a
/// coming transport alone, a past transport alone and a past return trip of Heath Day. The list
/// shows them as 1, 2, 3, then 4 and 5.
pub(crate) fn app() -> App {
    let mut app = bare_app();
    app.set_trips(vec![
        trip(5, "2025-09-06T16:00:00Z", Some(link(4, Direction::Return))),
        trip(3, "2026-06-01T08:00:00Z", None),
        trip(
            1,
            "2026-05-18T06:12:00Z",
            Some(link(1, Direction::Outbound)),
        ),
        trip(4, "2026-04-01T08:00:00Z", None),
        trip(2, "2026-05-20T15:00:00Z", Some(link(1, Direction::Return))),
    ]);
    app
}

/// The ids of the transports in the order of the list.
fn listed(app: &App) -> Vec<i64> {
    (0..app.order.len())
        .map(|index| app.trip_at(index).unwrap().id.0)
        .collect()
}

pub(crate) fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::from(code)
}

/// Clears the field with the focus of the search and types `text`.
pub(crate) fn type_in(app: &mut App, text: &str) {
    let clear = KeyEvent::new(KeyCode::Char('u'), KeyModifiers::CONTROL);
    app.search_key(&clear);
    for character in text.chars() {
        app.search_key(&key(KeyCode::Char(character)));
    }
}

/// `s`, then the texts of the three fields.
pub(crate) fn fill(app: &mut App, from: &str, to: &str, when: &str) {
    app.apply(crate::tui::transport::keys::Action::EditSearch);
    for (field, text) in [(Field::From, from), (Field::To, to), (Field::When, when)] {
        app.form.field = field;
        type_in(app, text);
    }
}

/// A result of a search at `departure`.
pub(crate) fn found(departure: &str, arrival: &str) -> Found {
    Found {
        itinerary: itinerary(departure, arrival),
        json: format!("{{\"startTime\": \"{departure}\"}}"),
    }
}

/// The search of Enter in a filled form.
pub(crate) fn search_of(command: Option<Command>) -> Search {
    match command {
        Some(Command::Search(search)) => *search,
        other => panic!("no search: {other:?}"),
    }
}

/// A hit of the place search or a stop at `latitude`.
pub(crate) fn hit(name: &str, latitude: f64) -> Hit {
    Hit {
        name: name.to_owned(),
        region: Some("Example Region".to_owned()),
        country: Some("Germany".to_owned()),
        country_code: Some("DE".to_owned()),
        latitude,
        longitude: 11.0,
        timezone: None,
    }
}

/// `gt` on `id` with no stop near the track end, so the field keeps the point of the track.
pub(crate) fn gt(app: &mut App, id: AdventureId) {
    if let Some(Command::FindStops { query, .. }) = app.open_adventure(id) {
        assert_eq!(app.places_found(&query, Ok(Vec::new())), None);
    }
}

/// A search from home to Ridge Trail on 18 May.
pub(crate) fn list_search() -> Search {
    Search {
        origin: "Ashford".to_owned(),
        destination: "Example Village".to_owned(),
        query: crate::transit::Query {
            from: Coordinate {
                latitude: 51.34,
                longitude: 12.37,
            },
            to: Coordinate {
                latitude: 50.0,
                longitude: 10.0,
            },
            time: at("2026-05-18T07:00:00Z"),
            arrive_by: false,
        },
        attachment: None,
    }
}
