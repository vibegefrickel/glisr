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
    /// The offline file for the name of a point (O2d). `None` reads no file.
    pub(crate) offline: Option<&'a crate::offline::Source>,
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
        Some(coordinates) => by_coordinates(client, bases, coordinates?, output).await?,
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
    bases: &Bases<'_>,
    coordinates: Coordinates,
    output: &mut impl Write,
) -> anyhow::Result<Place> {
    let mut place = Place::at(coordinates.latitude, coordinates.longitude);
    match reverse::reverse(
        client,
        bases.reverse,
        place.latitude,
        place.longitude,
        bases.offline,
    )
    .await
    {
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
mod tests;
