//! The protected areas along a track: the WFS of the BfN for Germany (`bfn`), Overpass for OSM
//! (`overpass`), the outline of Germany (`germany`, pure), the lines of a query along the track
//! (`corridor`, pure) and the sections of the track inside each area (`sections`, pure). The
//! fetch asks the BfN along the parts of the track near Germany, and Overpass along the parts
//! outside Germany. An OSM section that a BfN section covers drops.

pub(crate) mod bfn;
pub(crate) mod corridor;
pub(crate) mod germany;
pub(crate) mod overpass;
pub(crate) mod sections;

use std::time::Duration;

use crate::{
    http,
    model::{AreaSection, AreaSource, AreaWrite, Coordinate, Track},
};

/// The wait for one answer. Overpass stops a query after the 60 s of `[timeout:60]`, and a busy
/// server sent that remark after 94 s, so the wait is longer.
const TIMEOUT: Duration = Duration::from_secs(120);

/// The services of the fetch. A test points them at the test server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AreaSites {
    /// The WFS of the BfN.
    pub(crate) bfn: String,
    /// The wait before the one retry of a failed request to the BfN.
    pub(crate) bfn_retry: Duration,
    /// The interpreter of Overpass.
    pub(crate) overpass: overpass::Interpreter,
}

impl Default for AreaSites {
    fn default() -> Self {
        Self {
            bfn: bfn::WFS.to_owned(),
            bfn_retry: bfn::RETRY_WAIT,
            overpass: overpass::Interpreter::default(),
        }
    }
}

impl AreaSites {
    /// Both services below the base URL of the test server, without a wait.
    #[cfg(test)]
    pub(crate) fn below(base: &str) -> Self {
        Self {
            bfn: format!("{base}/wfs"),
            bfn_retry: Duration::ZERO,
            overpass: overpass::Interpreter::below(base),
        }
    }
}

/// The outcome of one source of a fetch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Outcome {
    /// The source answered in full, or the track does not need it. Its sections replace the
    /// stored ones, and the source gets its mark. The note names a layer with the most features
    /// of one answer: a new fetch gives the same answer.
    Complete {
        sections: Vec<AreaSection>,
        note: Option<String>,
    },
    /// A layer or the service did not answer, or Overpass stopped early. The sections can miss
    /// areas, so the stored sections of the source stay without a mark, and the note names the
    /// cause.
    Failed(String),
}

/// The result of a fetch: the outcome of each source that the fetch asked. A source with a mark
/// is not asked, and its outcome is `None`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Fetched {
    pub(crate) bfn: Option<Outcome>,
    pub(crate) osm: Option<Outcome>,
}

/// The end of the note of a failed source.
const KEPT: &str = "The stored areas stay.";

impl Fetched {
    /// The outcomes, the BfN first.
    fn outcomes(&self) -> impl Iterator<Item = &Outcome> {
        [self.bfn.as_ref(), self.osm.as_ref()].into_iter().flatten()
    }

    /// `true` when a source failed.
    pub(crate) fn failed(&self) -> bool {
        self.outcomes()
            .any(|outcome| matches!(outcome, Outcome::Failed(_)))
    }

    /// The causes of the failed sources with `KEPT`, then the notes of the complete sources.
    /// `None` without a cause and without a note.
    pub(crate) fn note(&self) -> Option<String> {
        let mut parts: Vec<&str> = self
            .outcomes()
            .filter_map(|outcome| match outcome {
                Outcome::Failed(cause) => Some(cause.as_str()),
                Outcome::Complete { .. } => None,
            })
            .collect();
        if !parts.is_empty() {
            parts.push(KEPT);
        }
        parts.extend(self.outcomes().filter_map(|outcome| match outcome {
            Outcome::Complete { note, .. } => note.as_deref(),
            Outcome::Failed(_) => None,
        }));
        (!parts.is_empty()).then(|| parts.join(" "))
    }

    /// What the store writes for this result, with the stored sections `stored` of the track.
    /// A complete source replaces its sections and gets its mark. An OSM section that a BfN
    /// section covers drops: a new OSM result drops against the stored BfN sections, and a new
    /// BfN result drops the stored OSM sections that it covers, without a mark for OSM.
    pub(crate) fn writes(&self, stored: &[AreaSection]) -> Vec<AreaWrite> {
        let fresh = |outcome: Option<&Outcome>| match outcome {
            Some(Outcome::Complete { sections, .. }) => Some(sections.clone()),
            _ => None,
        };
        let stored_of = |source: AreaSource| -> Vec<AreaSection> {
            stored
                .iter()
                .filter(|section| section.source == source)
                .cloned()
                .collect()
        };
        let bfn_new = fresh(self.bfn.as_ref());
        let osm_new = fresh(self.osm.as_ref());
        let stored_osm = stored_of(AreaSource::Osm);
        let bfn_now = bfn_new
            .clone()
            .unwrap_or_else(|| stored_of(AreaSource::Bfn));
        let osm_now = osm_new.clone().unwrap_or_else(|| stored_osm.clone());
        let osm_kept: Vec<AreaSection> =
            sections::without_doubles(bfn_now.into_iter().chain(osm_now).collect())
                .into_iter()
                .filter(|section| section.source == AreaSource::Osm)
                .collect();
        let mut writes = Vec::new();
        let bfn_changed = bfn_new.is_some();
        if let Some(sections) = bfn_new {
            writes.push(AreaWrite {
                source: AreaSource::Bfn,
                sections,
                mark: true,
            });
        }
        let osm_changed = osm_new.is_some() || osm_kept.len() != stored_osm.len();
        if osm_changed && (osm_new.is_some() || bfn_changed) {
            writes.push(AreaWrite {
                source: AreaSource::Osm,
                sections: osm_kept,
                mark: osm_new.is_some(),
            });
        }
        writes
    }
}

/// What names a track at the start of a fetch. A new import or a merge changes the files or the
/// distance, and the result of the fetch belongs to the old track.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Stamp {
    pub(crate) file_names: Vec<String>,
    pub(crate) distance_m: u32,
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

/// What a fetch does with one source.
enum Ask<T> {
    /// The source has its mark, so the fetch leaves it out.
    Marked,
    /// The track does not need the source, so it completes without a request and a section.
    Needless,
    /// The requests of the source.
    Send(T),
    /// The requests cannot go out, so the source fails without a request, and the text names
    /// the cause.
    Refused(String),
}

/// The requests of a fetch: the filters of the BfN and the queries of Overpass.
struct Plan {
    bfn: Ask<Vec<String>>,
    osm: Ask<Vec<String>>,
}

impl Plan {
    /// The requests along `lines`, with the URL of the BfN below `bfn`, for the sources without
    /// a mark in `marked`.
    fn of(bfn: &str, lines: &[Vec<Coordinate>], marked: &[AreaSource]) -> Result<Self, String> {
        let bfn = if marked.contains(&AreaSource::Bfn) {
            Ask::Marked
        } else {
            let filters = bfn::filters(bfn, lines).map_err(|error| format!("{error:#}"))?;
            if filters.is_empty() {
                Ask::Needless
            } else {
                Ask::Send(filters)
            }
        };
        let osm = if marked.contains(&AreaSource::Osm) {
            Ask::Marked
        } else {
            match overpass::queries(&germany::abroad(lines)) {
                Ok(queries) if queries.is_empty() => Ask::Needless,
                Ok(queries) => Ask::Send(queries),
                Err(cause) => Ask::Refused(cause),
            }
        };
        Ok(Self { bfn, osm })
    }
}

/// What one source gave.
enum Answer {
    /// The areas, and the note of a complete answer.
    Areas {
        areas: Vec<sections::Area>,
        note: Option<String>,
    },
    /// The cause of a failure. `down` is `true` when the whole service did not answer.
    Failed { cause: String, down: bool },
}

impl Answer {
    const fn none() -> Self {
        Self::Areas {
            areas: Vec::new(),
            note: None,
        }
    }

    /// A source that sends no request because of `cause`.
    const fn refused(cause: String) -> Self {
        Self::Failed { cause, down: false }
    }
}

/// The sections of the track `lines` from the sources without a mark in `marked`. When every
/// service that the fetch asks does not answer, the result is the error.
pub(crate) async fn fetch(
    sites: &AreaSites,
    lines: Vec<Vec<Coordinate>>,
    marked: Vec<AreaSource>,
) -> Result<Fetched, String> {
    let client = http::http_client(TIMEOUT).map_err(|error| format!("{error:#}"))?;
    let base = sites.bfn.clone();
    // The simplification and the test against the outline of Germany walk each point of a long
    // track.
    let (lines, plan) = tokio::task::spawn_blocking(move || {
        let plan = Plan::of(&base, &lines, &marked);
        (lines, plan)
    })
    .await
    .map_err(|error| format!("plan the requests along the track: {error}"))?;
    let plan = plan?;
    let asked = usize::from(matches!(plan.bfn, Ask::Send(_)))
        + usize::from(matches!(plan.osm, Ask::Send(_)));
    let bfn = match plan.bfn {
        Ask::Marked => None,
        Ask::Needless => Some(Answer::none()),
        Ask::Refused(cause) => Some(Answer::refused(cause)),
        Ask::Send(filters) => Some(ask_bfn(&client, sites, &filters).await),
    };
    let osm = match plan.osm {
        Ask::Marked => None,
        Ask::Needless => Some(Answer::none()),
        Ask::Refused(cause) => Some(Answer::refused(cause)),
        Ask::Send(queries) => Some(ask_osm(&client, sites, &queries).await),
    };
    let down: Vec<&str> = [&bfn, &osm]
        .into_iter()
        .flatten()
        .filter_map(|answer| match answer {
            Answer::Failed { cause, down: true } => Some(cause.trim_end_matches('.')),
            _ => None,
        })
        .collect();
    if asked > 0 && down.len() == asked {
        return Err(down.join(" · "));
    }
    tokio::task::spawn_blocking(move || Fetched {
        bfn: bfn.map(|answer| outcome(&lines, answer)),
        osm: osm.map(|answer| outcome(&lines, answer)),
    })
    .await
    .map_err(|error| format!("find the sections: {error}"))
}

/// The outcome of `answer`: its sections along `lines`, or its cause.
fn outcome(lines: &[Vec<Coordinate>], answer: Answer) -> Outcome {
    match answer {
        Answer::Areas { areas, note } => Outcome::Complete {
            sections: sections::sections(lines, &areas),
            note,
        },
        Answer::Failed { cause, .. } => Outcome::Failed(cause),
    }
}

/// The answer of the BfN to `filters`.
async fn ask_bfn(client: &reqwest::Client, sites: &AreaSites, filters: &[String]) -> Answer {
    match bfn::areas(client, (&sites.bfn, sites.bfn_retry), filters).await {
        Ok(layers) if layers.failed.is_empty() => Answer::Areas {
            areas: layers.areas,
            note: (!layers.full.is_empty()).then(|| layers.full.join(" ")),
        },
        Ok(layers) => Answer::Failed {
            cause: layers.failed.join(" "),
            down: false,
        },
        Err(error) => Answer::Failed {
            cause: format!("The BfN does not answer: {error:#}."),
            down: true,
        },
    }
}

/// The answer of Overpass to `queries`, one after the other. An area that two queries find
/// counts once. The first failure ends the fetch of the source. Only a failure of the first query
/// counts as a service that does not answer.
async fn ask_osm(client: &reqwest::Client, sites: &AreaSites, queries: &[String]) -> Answer {
    let mut areas: Vec<sections::Area> = Vec::new();
    for (index, query) in queries.iter().enumerate() {
        match overpass::areas(client, &sites.overpass, query).await {
            Ok(found) => {
                if let Some(remark) = found.remark {
                    return Answer::Failed {
                        cause: format!(
                            "Overpass stopped early, so OSM areas can be missing: {remark}."
                        ),
                        down: false,
                    };
                }
                for area in found.areas {
                    if !areas.iter().any(|known| known.id == area.id) {
                        areas.push(area);
                    }
                }
            }
            Err(error) => {
                return Answer::Failed {
                    cause: format!("Overpass does not answer: {error:#}."),
                    down: index == 0,
                };
            }
        }
    }
    Answer::Areas { areas, note: None }
}

#[cfg(test)]
mod tests;
