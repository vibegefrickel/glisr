//! The tests of the state of the Transport tab, and the invented home, app and itinerary that the
//! draw tests share. The adventures come from the tests of the Routes tab.

mod add;
mod links;
mod list;
mod picker;
mod prompt;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use jiff::Timestamp;

use super::*;
use crate::{
    model::{Itinerary, Leg, TransitStop},
    tui::{routes::app::tests::adventures, transport::keys::Action},
};

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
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

/// The app in UTC on the invented adventures, each with a stored return trip, so the list shows
/// all of them: Valley Walk, Lake Loop, Ridge Trail and Heath Day.
pub(crate) fn app() -> App {
    let mut app = bare_app();
    let trips = app
        .adventures
        .iter()
        .map(|adventure| Trip {
            adventure: adventure.id,
            ..ridge_trip(Direction::Return)
        })
        .collect();
    app.set_trips(trips);
    app
}

/// The app in UTC on the invented adventures without a stored trip: the list is empty.
pub(crate) fn bare_app() -> App {
    App::new(adventures(), Layout::Maximal, TimeZone::UTC)
}

/// Stores `trip` in place of the trip of its adventure and its direction.
pub(crate) fn store_trip(app: &mut App, trip: Trip) {
    let mut trips = app.trips.clone();
    trips.retain(|old| (old.adventure, old.direction) != (trip.adventure, trip.direction));
    trips.push(trip);
    app.set_trips(trips);
}

/// The app on Ridge Trail, with both dates and both tracks, and with home.
fn on_ridge() -> App {
    let mut app = app();
    app.places = vec![home()];
    app.select_adventure(AdventureId(1));
    app
}

fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::from(code)
}

/// Types `text` into the open dialog, after a clear of the field.
fn type_in(app: &mut App, text: &str) {
    let clear = KeyEvent::new(KeyCode::Char('u'), KeyModifiers::CONTROL);
    app.dialog_key(&clear);
    for character in text.chars() {
        app.dialog_key(&key(KeyCode::Char(character)));
    }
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

fn found(departure: &str, arrival: &str) -> Found {
    Found {
        itinerary: itinerary(departure, arrival),
        json: format!("{{\"startTime\": \"{departure}\"}}"),
    }
}

/// A stored trip of Ridge Trail.
pub(crate) fn ridge_trip(direction: Direction) -> Trip {
    Trip {
        adventure: AdventureId(1),
        direction,
        origin: "Ashford".to_owned(),
        destination: "Example Village".to_owned(),
        itinerary: itinerary("2026-05-18T06:12:00Z", "2026-05-18T08:00:00Z"),
        fetched_at: at("2026-05-01T10:00:00Z"),
    }
}

/// `f` and Enter on the prompt with `time`.
fn search(app: &mut App, time: &str) -> Option<Command> {
    assert_eq!(app.apply(Action::Search), None);
    type_in(app, time);
    app.dialog_key(&key(KeyCode::Enter))
}
