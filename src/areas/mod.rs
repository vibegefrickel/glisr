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

/// The result of a fetch: the sections, and a note when a service or a layer did not answer or
/// can miss areas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Fetched {
    pub(crate) sections: Vec<AreaSection>,
    pub(crate) note: Option<String>,
}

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
/// asks fails, the result is the error.
pub(crate) async fn fetch(
    sites: &AreaSites,
    lines: Vec<Vec<Coordinate>>,
    bounds: (Coordinate, Coordinate),
) -> Result<Fetched, String> {
    let client = http::http_client(TIMEOUT).map_err(|error| format!("{error:#}"))?;
    let mut areas = Vec::new();
    let mut errors = Vec::new();
    let mut notes = Vec::new();
    let ask_bfn = bfn::touches_germany(bounds);
    let ask_osm = !germany::holds(&lines);
    if ask_bfn {
        match bfn::areas(&client, &sites.bfn, bounds).await {
            Ok(layers) => {
                areas.extend(layers.areas);
                notes.extend(layers.problems);
            }
            Err(error) => errors.push(format!("The BfN does not answer: {error:#}")),
        }
    }
    if ask_osm {
        match overpass::areas(&client, &sites.overpass, bounds).await {
            Ok(found) => areas.extend(found),
            Err(error) => errors.push(format!("Overpass does not answer: {error:#}")),
        }
    }
    let asked = usize::from(ask_bfn) + usize::from(ask_osm);
    if !errors.is_empty() && errors.len() == asked {
        return Err(errors.join(" · "));
    }
    let sections = tokio::task::spawn_blocking(move || {
        sections::without_doubles(sections::sections(&lines, &areas))
    })
    .await
    .map_err(|error| format!("find the sections: {error}"))?;
    errors.extend(notes);
    Ok(Fetched {
        sections,
        note: (!errors.is_empty()).then(|| errors.join(" ")),
    })
}

#[cfg(test)]
mod tests;
