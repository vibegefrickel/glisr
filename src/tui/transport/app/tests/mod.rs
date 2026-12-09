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
    model::{Itinerary, Leg, TransitStop},
    tui::routes::app::tests::adventures,
};
use crossterm::event::{KeyCode, KeyModifiers};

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

/// An itinerary of one ride at `departure`, from Ashford Hbf at 51.3° to Fernhill at 50.1°.
pub(crate) fn itinerary(departure: &str, arrival: &str) -> Itinerary {
    let stop = |name: &str, latitude: f64| TransitStop {
        name: name.to_owned(),
        platform: None,
        point: Some(Coordinate {
            latitude,
            longitude: 11.0,
        }),
    };
    Itinerary {
        departure: at(departure),
        arrival: at(arrival),
        transfers: 0,
        legs: vec![Leg {
            mode: "REGIONAL_RAIL".to_owned(),
            line: Some("RE 9".to_owned()),
            from: stop("Ashford Hbf", 51.3),
            to: stop("Fernhill", 50.1),
            departure: at(departure),
            arrival: at(arrival),
        }],
    }
}

/// A way from Ashford to `Stop {id}` at `departure`.
pub(crate) fn way(id: i64, departure: &str) -> Trip {
    let arrival = (at(departure) + jiff::SignedDuration::from_mins(108)).to_string();
    Trip {
        neighbours: crate::model::Neighbours::default(),
        origin: "Ashford".to_owned(),
        destination: format!("Stop {id}"),
        itinerary: itinerary(departure, &arrival),
        fetched_at: at("2026-05-01T10:00:00Z"),
    }
}

/// A one-way transport `id` at `departure`, linked to the adventure `adventure`.
pub(crate) fn transport(id: i64, departure: &str, adventure: Option<i64>) -> Transport {
    Transport {
        id: TransportId(id),
        adventure: adventure.map(AdventureId),
        there: way(id, departure),
        back: None,
    }
}

/// The transport of Ridge Trail: Ashford to Example Village on 18 May, and with `back` the way
/// back on 20 May from the stop Fernhill, where the way there ends.
pub(crate) fn ridge_transport(back: bool) -> Transport {
    let back = back.then(|| {
        let mut back = Trip {
            origin: "Example Village".to_owned(),
            destination: "Ashford".to_owned(),
            ..way(2, "2026-05-20T15:00:00Z")
        };
        let ride = &mut back.itinerary.legs[0];
        std::mem::swap(&mut ride.from, &mut ride.to);
        back
    });
    // The way there arrives two minutes before the first result of `list_search`.
    let there = Trip {
        destination: "Example Village".to_owned(),
        itinerary: itinerary("2026-05-18T06:12:00Z", "2026-05-18T07:58:00Z"),
        ..way(1, "2026-05-18T06:12:00Z")
    };
    Transport {
        there,
        back,
        ..transport(1, "2026-05-18T06:12:00Z", Some(1))
    }
}

/// The bare app with four transports: Ridge Trail there and back, a coming transport alone, a
/// past transport alone and a past transport of Heath Day. The list shows them as 1, 3, then 4
/// and 5.
pub(crate) fn app() -> App {
    let mut app = bare_app();
    app.set_transports(vec![
        transport(5, "2025-09-06T16:00:00Z", Some(4)),
        transport(3, "2026-06-01T08:00:00Z", None),
        ridge_transport(true),
        transport(4, "2026-04-01T08:00:00Z", None),
    ]);
    app
}

/// The ids of the transports in the order of the list.
fn listed(app: &App) -> Vec<i64> {
    (0..app.order.len())
        .map(|index| app.transport_at(index).unwrap().id.0)
        .collect()
}

pub(crate) fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::from(code)
}

/// Clears the line of the search and types `text`.
pub(crate) fn type_in(app: &mut App, text: &str) {
    let clear = KeyEvent::new(KeyCode::Char('u'), KeyModifiers::CONTROL);
    app.search_key(&clear);
    for character in text.chars() {
        app.search_key(&key(KeyCode::Char(character)));
    }
}

/// `s`, then the line.
pub(crate) fn fill(app: &mut App, line: &str) {
    app.apply(crate::tui::transport::keys::Action::EditSearch);
    type_in(app, line);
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
        back: None,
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
        way: None,
    }
}
