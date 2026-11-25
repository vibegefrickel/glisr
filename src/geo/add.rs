//! `glisr weather add <query>`: the add dialog of the Weather tab on the command line. The input
//! and the output are parameters, so a test drives the command without a terminal.

use std::io::{BufRead, Write};

use anyhow::{Context, bail};

use crate::{
    geo::{
        coordinates::{self, Coordinates},
        reverse,
        search::{self, Hit},
    },
    model::Place,
    store::Store,
};

/// The two services that the command asks. A test points both at the test server.
pub(crate) struct Bases<'a> {
    pub(crate) search: &'a str,
    pub(crate) reverse: &'a str,
}

/// Adds the place of the query to the end of the places and writes the place to `output`. Two
/// numbers with a comma are coordinates, and Nominatim gives the name. Other text goes to the
/// search. If the search finds more than one place, the command asks for a number on `input`.
pub(crate) async fn add(
    client: &reqwest::Client,
    bases: &Bases<'_>,
    store: &Store,
    query: &str,
    input: &mut impl BufRead,
    output: &mut impl Write,
) -> anyhow::Result<Place> {
    let query = query.trim();
    let place = match coordinates::of_text(query) {
        Some(coordinates) => by_coordinates(client, bases.reverse, coordinates?, output).await?,
        None => by_search(client, bases.search, query, input, output).await?,
    };
    store.add_place(&place)?;
    writeln!(
        output,
        "Added {} ({}) to the places",
        place.title(),
        place.coordinates()
    )?;
    Ok(place)
}

/// If Nominatim fails, the place has no name, and the output says so.
async fn by_coordinates(
    client: &reqwest::Client,
    base: &str,
    coordinates: Coordinates,
    output: &mut impl Write,
) -> anyhow::Result<Place> {
    let mut place = Place::at(coordinates.latitude, coordinates.longitude);
    match reverse::reverse(client, base, place.latitude, place.longitude).await {
        Ok(closest) => closest.name_place(&mut place),
        Err(error) => writeln!(
            output,
            "No name for {}: {error:#}. The title is the coordinates.",
            place.coordinates()
        )?,
    }
    Ok(place)
}

async fn by_search(
    client: &reqwest::Client,
    base: &str,
    query: &str,
    input: &mut impl BufRead,
    output: &mut impl Write,
) -> anyhow::Result<Place> {
    let hits = search::search(client, base, query).await?;
    match hits.as_slice() {
        [] => bail!("no place found for {query}"),
        [hit] => Ok(hit.to_place()),
        _ => Ok(choose(&hits, input, output)?.to_place()),
    }
}

/// Prints the hits with numbers and reads the number of one hit.
fn choose<'a>(
    hits: &'a [Hit],
    input: &mut impl BufRead,
    output: &mut impl Write,
) -> anyhow::Result<&'a Hit> {
    for (index, hit) in hits.iter().enumerate() {
        writeln!(output, "{:>2}  {}", index + 1, hit.label())?;
    }
    write!(output, "Number of the place (1-{}): ", hits.len())?;
    output.flush()?;
    let mut line = String::new();
    input.read_line(&mut line).context("read the number")?;
    let text = line.trim();
    text.parse::<usize>()
        .ok()
        .and_then(|number| number.checked_sub(1))
        .and_then(|index| hits.get(index))
        .with_context(|| format!("`{text}` is not a number from 1 to {}", hits.len()))
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::{
        http::{
            self,
            server::{Reply, Server},
        },
        paths::Paths,
    };

    const SEVERAL: &str = include_str!("fixtures/search_leipzig.json");
    const ONE: &str = r#"{"results":[{"name":"Talheim","admin1":"Example Region",
        "country":"Germany","latitude":48.771,"longitude":9.882}]}"#;
    const VILLAGE: &str = include_str!("fixtures/reverse_weissenbach.json");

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
}
