//! The places of the Weather tab: the save of the TUI next to `glisr weather add`, and the
//! checks of each insert.

use std::collections::HashSet;

use super::Bench;
use crate::model::{Place, PlaceId};

/// A place without a star.
fn place(name: &str, country: Option<&str>, latitude: f64, longitude: f64) -> Place {
    Place {
        latitude,
        longitude,
        name: Some(name.to_owned()),
        country: country.map(str::to_owned),
        starred: false,
    }
}

/// Four places, as the TUI loads them.
fn places() -> Vec<Place> {
    vec![
        place("Talheim", Some("Example Region"), 48.7710, 9.8820),
        Place {
            starred: true,
            ..place("Leipzig", Some("Saxony"), 51.3396, 12.3713)
        },
        place("Bergdorf", Some("Hills"), 50.4289, 12.9541),
        Place {
            name: None,
            ..place("", None, 53.5507, 9.9930)
        },
    ]
}

/// The ids of `places`, as the TUI keeps them after a load.
fn ids(places: &[Place]) -> HashSet<PlaceId> {
    places.iter().map(Place::id).collect()
}

/// The names of the stored places, in their order. A place without a name gives "".
fn names(bench: &Bench) -> Vec<String> {
    bench
        .store
        .places()
        .unwrap()
        .iter()
        .map(|place| place.name.clone().unwrap_or_default())
        .collect()
}

#[test]
fn a_save_of_the_tui_keeps_a_place_that_another_process_added() {
    let bench = Bench::new();
    let loaded = places();
    bench.store.save_places(&loaded).unwrap();
    let foreign = place("Oberhof", Some("Thuringia"), 50.7050, 10.7266);
    bench.store.add_place(&foreign).unwrap();
    // The TUI removes Bergdorf and writes the three places that it still has.
    let mut edited = loaded.clone();
    edited.remove(2);
    let list = bench
        .store
        .save_known_places(&edited, &ids(&loaded))
        .unwrap();
    assert_eq!(list.len(), 4);
    assert_eq!(list[3], foreign);
    assert_eq!(names(&bench), ["Talheim", "Leipzig", "", "Oberhof"]);
}

#[test]
fn a_save_of_the_tui_drops_the_places_that_it_knew_and_removed() {
    let bench = Bench::new();
    let loaded = places();
    bench.store.save_places(&loaded).unwrap();
    let list = bench.store.save_known_places(&[], &ids(&loaded)).unwrap();
    assert!(list.is_empty());
    assert!(bench.store.places().unwrap().is_empty());
}

#[test]
fn a_save_with_two_places_of_one_id_keeps_the_old_places() {
    let bench = Bench::new();
    let loaded = places();
    bench.store.save_places(&loaded).unwrap();
    let twice = vec![loaded[0].clone(), loaded[0].clone()];
    let error = bench
        .store
        .save_known_places(&twice, &ids(&loaded))
        .unwrap_err();
    assert!(error.to_string().contains("in the list already"), "{error}");
    assert_eq!(bench.store.places().unwrap(), loaded);
}

#[test]
fn an_insert_refuses_coordinates_out_of_range() {
    let bench = Bench::new();
    let error = bench
        .store
        .add_place(&place("North", None, 91.0, 12.0))
        .unwrap_err();
    assert!(error.to_string().contains("latitude"), "{error}");
    let error = bench
        .store
        .add_place(&place("East", None, 50.0, 181.0))
        .unwrap_err();
    assert!(error.to_string().contains("longitude"), "{error}");
    assert!(bench.store.places().unwrap().is_empty());
}
