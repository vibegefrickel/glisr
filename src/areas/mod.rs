//! The protected areas along a track: the WFS of the BfN for Germany (`bfn`), Overpass for OSM
//! (`overpass`), the outline of Germany (`germany`, pure) and the sections of the track inside
//! each area (`sections`, pure). The fetch asks the BfN when the box of the track meets Germany,
//! and Overpass only when a point of the track lies outside Germany. An OSM section that a BfN
//! section covers drops.

pub(crate) mod bfn;
pub(crate) mod germany;
pub(crate) mod overpass;
pub(crate) mod sections;

use std::time::Duration;

use crate::{
    http,
    model::{AreaSection, Coordinate, Track},
};

/// The wait for one answer. A WFS layer or an Overpass query of a long track takes a while.
const TIMEOUT: Duration = Duration::from_secs(90);

/// The services of the fetch. A test points them at the test server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AreaSites {
    /// The WFS of the BfN.
    pub(crate) bfn: String,
    /// The interpreter of Overpass.
    pub(crate) overpass: overpass::Interpreter,
}

impl Default for AreaSites {
    fn default() -> Self {
        Self {
            bfn: bfn::WFS.to_owned(),
            overpass: overpass::Interpreter::default(),
        }
    }
}

impl AreaSites {
    /// Both services below the base URL of the test server.
    #[cfg(test)]
    pub(crate) fn below(base: &str) -> Self {
        Self {
            bfn: format!("{base}/wfs"),
            overpass: overpass::Interpreter::below(base),
        }
    }
}

/// The result of a fetch that one service or more answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Fetched {
    /// Every service and every layer answered, so the sections go into the store. The note
    /// names a layer with the most features of one answer: a new fetch gives the same answer.
    Complete {
        sections: Vec<AreaSection>,
        note: Option<String>,
    },
    /// A layer or a service did not answer, or Overpass stopped early. The sections can miss
    /// areas, so the stored areas stay, and the note names the cause.
    Partial(String),
}

/// The end of the note of a partial result.
const KEPT: &str = "The stored areas stay.";

/// What names a track at the start of a fetch. A new import or a merge changes the files or the
/// distance, and the result of the fetch belongs to the old track.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Stamp {
    file_names: Vec<String>,
    distance_m: u32,
}

impl Stamp {
    /// The stamp of `track` now.
    pub(crate) fn of(track: &Track) -> Self {
        Self {
            file_names: track.file_names.clone(),
            distance_m: track.stats.distance_m,
        }
    }
}

/// The sections of the track `lines` with the box `bounds`. When every service that the fetch
/// asks fails, the result is the error. When a part fails, the result is `Partial`.
pub(crate) async fn fetch(
    sites: &AreaSites,
    lines: Vec<Vec<Coordinate>>,
    bounds: (Coordinate, Coordinate),
) -> Result<Fetched, String> {
    let client = http::http_client(TIMEOUT).map_err(|error| format!("{error:#}"))?;
    let ask_bfn = bfn::touches_germany(bounds);
    // The test against the outline of Germany walks each point of a long track.
    let (lines, inside) = tokio::task::spawn_blocking(move || {
        let inside = germany::holds(&lines);
        (lines, inside)
    })
    .await
    .map_err(|error| format!("test the track against Germany: {error}"))?;
    let ask_osm = !inside;
    let mut areas = Vec::new();
    let mut errors = Vec::new();
    let mut missing = Vec::new();
    let mut full = Vec::new();
    if ask_bfn {
        match bfn::areas(&client, &sites.bfn, bounds).await {
            Ok(layers) => {
                areas.extend(layers.areas);
                missing.extend(layers.failed);
                full.extend(layers.full);
            }
            Err(error) => errors.push(format!("The BfN does not answer: {error:#}")),
        }
    }
    if ask_osm {
        match overpass::areas(&client, &sites.overpass, bounds).await {
            Ok(found) => match found.remark {
                None => areas.extend(found.areas),
                Some(remark) => missing.push(format!(
                    "Overpass stopped early, so OSM areas can be missing: {remark}."
                )),
            },
            Err(error) => errors.push(format!("Overpass does not answer: {error:#}")),
        }
    }
    let asked = usize::from(ask_bfn) + usize::from(ask_osm);
    if !errors.is_empty() && errors.len() == asked {
        return Err(errors.join(" · "));
    }
    if !errors.is_empty() || !missing.is_empty() {
        let mut note: Vec<String> = errors.iter().map(|error| format!("{error}.")).collect();
        note.extend(missing);
        note.push(KEPT.to_owned());
        return Ok(Fetched::Partial(note.join(" ")));
    }
    let sections = tokio::task::spawn_blocking(move || {
        sections::without_doubles(sections::sections(&lines, &areas))
    })
    .await
    .map_err(|error| format!("find the sections: {error}"))?;
    Ok(Fetched::Complete {
        sections,
        note: (!full.is_empty()).then(|| full.join(" ")),
    })
}

#[cfg(test)]
mod tests;
