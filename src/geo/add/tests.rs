//! `glisr weather add` against the test server: one hit, several hits with a number,
//! coordinates with the name of Nominatim, and the errors.

use std::time::Duration;

use super::*;
use crate::{
    http::{
        self,
        server::{Reply, Server},
    },
    paths::Paths,
};

const SEVERAL: &str = include_str!("../fixtures/search_leipzig.json");
const ONE: &str = r#"{"results":[{"name":"Talheim","admin1":"Example Region",
        "country":"Germany","latitude":48.771,"longitude":9.882}]}"#;
const VILLAGE: &str = include_str!("../fixtures/reverse_weissenbach.json");

struct Run {
    result: anyhow::Result<Place>,
    output: String,
    store: Store,
    _dir: tempfile::TempDir,
}

fn store_below(dir: &tempfile::TempDir) -> Store {
    Store::open(Paths::below(dir.path()).database_file()).unwrap()
}

async fn run(query: &str, replies: Vec<(&str, Reply)>, typed: &str) -> Run {
    let server = Server::start(replies).await;
    let dir = tempfile::tempdir().unwrap();
    let store = store_below(&dir);
    let client = http::http_client(Duration::from_secs(5)).unwrap();
    let bases = Bases {
        search: server.base(),
        reverse: server.base(),
        offline: None,
    };
    let mut output = Vec::new();
    let result = add(
        &client,
        &bases,
        &store,
        query,
        &mut typed.as_bytes(),
        &mut output,
    )
    .await;
    Run {
        result,
        output: String::from_utf8(output).unwrap(),
        store,
        _dir: dir,
    }
}

fn saved(run: &Run) -> Vec<Place> {
    run.store.places().unwrap()
}

#[tokio::test]
async fn one_result_is_added_without_a_question() {
    let run = run("Talheim", vec![("/v1/search", Reply::ok(ONE))], "").await;
    let place = run.result.as_ref().unwrap();
    assert_eq!(place.title(), "Talheim, Example Region");
    assert!(
        run.output
            .starts_with("Added Talheim, Example Region (48.7710, 9.8820) to the places")
    );
    assert!(!run.output.contains("Number"));
    assert_eq!(saved(&run), std::slice::from_ref(place));
}

#[tokio::test]
async fn several_results_ask_for_a_number() {
    let run = run("Leipzig", vec![("/v1/search", Reply::ok(SEVERAL))], "3\n").await;
    let place = run.result.as_ref().unwrap();
    assert_eq!(place.name.as_deref(), Some("Leipzig Bluff, Tasmania"));
    assert!(
        run.output
            .contains(" 1  Leipzig, Saxony, Germany · 51.3396, 12.3713\n")
    );
    assert!(run.output.contains("Number of the place (1-8): "));
    assert_eq!(saved(&run).len(), 1);
}

#[tokio::test]
async fn a_bad_number_adds_nothing() {
    for typed in ["x\n", "0\n", "9\n", "-1\n", ""] {
        let run = run("Leipzig", vec![("/v1/search", Reply::ok(SEVERAL))], typed).await;
        let error = format!("{:#}", run.result.as_ref().unwrap_err());
        assert!(
            error.contains("is not a number from 1 to 8"),
            "{typed:?}: {error}"
        );
        assert!(saved(&run).is_empty(), "{typed:?}");
    }
}

#[tokio::test]
async fn a_search_without_hits_is_an_error() {
    let run = run("Xyzzy", vec![("/v1/search", Reply::ok("{}"))], "").await;
    let error = format!("{:#}", run.result.unwrap_err());
    assert!(error.contains("no place found for Xyzzy"), "{error}");
}

#[tokio::test]
async fn coordinates_out_of_range_are_an_error_and_no_search() {
    let run = run("91, 12", Vec::new(), "").await;
    assert!(saved(&run).is_empty());
    let error = format!("{:#}", run.result.unwrap_err());
    assert!(error.contains("latitude must be from -90 to 90"), "{error}");
}

#[tokio::test]
async fn coordinates_take_the_name_of_nominatim() {
    let run = run(
        " 47.4 , 10.4467 ",
        vec![("/reverse", Reply::ok(VILLAGE))],
        "",
    )
    .await;
    let place = run.result.as_ref().unwrap();
    assert_eq!(place.title(), "Weißenbach am Lech, Tyrol");
    assert_eq!((place.latitude, place.longitude), (47.4, 10.4467));
    assert_eq!(saved(&run), std::slice::from_ref(place));
}

#[tokio::test]
async fn coordinates_without_an_answer_of_nominatim_have_no_name() {
    let run = run("47.4, 10.4467", vec![("/reverse", Reply::status(500))], "").await;
    let place = run.result.as_ref().unwrap();
    assert_eq!(place.name, None);
    assert_eq!(place.title(), "47.4000, 10.4467");
    assert!(run.output.starts_with("No name for 47.4000, 10.4467: "));
    assert_eq!(saved(&run), std::slice::from_ref(place));
}

#[tokio::test]
async fn a_place_in_the_list_is_an_error_and_the_places_stay() {
    let server = Server::start(vec![("/v1/search", Reply::ok(ONE))]).await;
    let dir = tempfile::tempdir().unwrap();
    let store = store_below(&dir);
    let client = http::http_client(Duration::from_secs(5)).unwrap();
    let bases = Bases {
        search: server.base(),
        reverse: server.base(),
        offline: None,
    };
    let known = Place {
        latitude: 48.771,
        longitude: 9.882,
        name: Some("Dorf".to_owned()),
        country: None,
        starred: true,
    };
    store.add_place(&known).unwrap();
    let mut output = Vec::new();
    let error = add(
        &client,
        &bases,
        &store,
        "Talheim",
        &mut &b""[..],
        &mut output,
    )
    .await
    .unwrap_err();
    assert!(format!("{error}").contains("is in the list already"));
    assert_eq!(store.places().unwrap(), [known]);
}

#[tokio::test]
async fn a_new_place_goes_to_the_end_of_the_list() {
    let server = Server::start(vec![("/v1/search", Reply::ok(ONE))]).await;
    let dir = tempfile::tempdir().unwrap();
    let store = store_below(&dir);
    let client = http::http_client(Duration::from_secs(5)).unwrap();
    let bases = Bases {
        search: server.base(),
        reverse: server.base(),
        offline: None,
    };
    let other = Place {
        latitude: 50.4289,
        longitude: 12.9541,
        name: Some("Bergdorf".to_owned()),
        country: None,
        starred: true,
    };
    store.add_place(&other).unwrap();
    add(
        &client,
        &bases,
        &store,
        "Talheim",
        &mut &b""[..],
        &mut Vec::new(),
    )
    .await
    .unwrap();
    let places = store.places().unwrap();
    assert_eq!(places[0], other);
    assert_eq!(places[1].name.as_deref(), Some("Talheim, Example Region"));
}

#[tokio::test]
async fn a_closed_output_fails_after_the_save_of_a_hit_and_before_the_save_of_coordinates() {
    use crate::test_support::FailingWriter;
    let server = Server::start(vec![
        ("/v1/search", Reply::ok(ONE)),
        ("/reverse", Reply::status(500)),
    ])
    .await;
    let dir = tempfile::tempdir().unwrap();
    let store = store_below(&dir);
    let client = http::http_client(Duration::from_secs(5)).unwrap();
    let bases = Bases {
        search: server.base(),
        reverse: server.base(),
        offline: None,
    };
    for (query, closed, saved_places) in [("Talheim", "Added", 1), ("47.4, 10.4467", "No name", 1)]
    {
        let result = add(
            &client,
            &bases,
            &store,
            query,
            &mut &b""[..],
            &mut FailingWriter(closed),
        )
        .await;
        assert!(result.is_err(), "{query}");
        // The hit is saved before the line "Added". The coordinates fail before the save.
        assert_eq!(store.places().unwrap().len(), saved_places, "{query}");
    }
    assert_eq!(
        store.places().unwrap()[0].title(),
        "Talheim, Example Region"
    );
}
