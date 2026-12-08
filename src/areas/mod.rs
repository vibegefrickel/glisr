//! The protected areas along a track: the WFS of the BfN for Germany (`bfn`), Overpass for OSM
//! (`overpass`), the outline of Germany (`germany`, pure), the lines of a query along the track
//! (`corridor`, pure) and the sections of the track inside each area (`sections`, pure). The
//! fetch asks the BfN along the parts of the track near Germany, and Overpass along the parts
//! outside Germany. An OSM section that a BfN section covers drops. The offline file answers
//! first (`Local`): the BfN copy for the parts near Germany, and the OSM areas for the parts
//! abroad inside its coverage. The web services answer the rest.

pub(crate) mod bfn;
pub(crate) mod corridor;
pub(crate) mod germany;
pub(crate) mod overpass;
pub(crate) mod sections;

use std::time::Duration;

use geo::Rect;

use crate::{
    http,
    model::{AreaSection, AreaSource, AreaWrite, Coordinate, Track},
    offline::{self, Source, read::Offline},
};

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
    /// The offline file gave the areas, and a web service could not answer for the rest of the
    /// track. The sections replace the stored ones, but the source gets no mark, so `r` and the
    /// next start ask again. The note names the cause.
    Partial {
        sections: Vec<AreaSection>,
        note: String,
    },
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
                Outcome::Complete { .. } | Outcome::Partial { .. } => None,
            })
            .collect();
        if !parts.is_empty() {
            parts.push(KEPT);
        }
        parts.extend(self.outcomes().filter_map(|outcome| match outcome {
            Outcome::Complete { note, .. } => note.as_deref(),
            Outcome::Partial { note, .. } => Some(note.as_str()),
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
            Some(Outcome::Complete { sections, .. } | Outcome::Partial { sections, .. }) => {
                Some(sections.clone())
            }
            _ => None,
        };
        let stored_of = |source: AreaSource| -> Vec<AreaSection> {
            stored
                .iter()
                .filter(|section| section.source == source)
                .cloned()
                .collect()
        };
        let unmarked = |outcome: Option<&Outcome>| matches!(outcome, Some(Outcome::Partial { .. }));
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
                mark: !unmarked(self.bfn.as_ref()),
            });
        }
        let osm_changed = osm_new.is_some() || osm_kept.len() != stored_osm.len();
        if osm_changed && (osm_new.is_some() || bfn_changed) {
            writes.push(AreaWrite {
                source: AreaSource::Osm,
                sections: osm_kept,
                mark: osm_new.is_some() && !unmarked(self.osm.as_ref()),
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
    /// a mark in `marked`. What `local` answers needs no request.
    fn of(
        bfn: &str,
        lines: &[Vec<Coordinate>],
        marked: &[AreaSource],
        local: &Local,
    ) -> Result<Self, String> {
        let bfn = if marked.contains(&AreaSource::Bfn) {
            Ask::Marked
        } else {
            let filters = bfn::filters(bfn, lines).map_err(|error| format!("{error:#}"))?;
            if filters.is_empty() || local.bfn.is_some() {
                Ask::Needless
            } else if let Some(cause) = &local.bfn_refused {
                Ask::Refused(cause.clone())
            } else {
                Ask::Send(filters)
            }
        };
        let osm = if marked.contains(&AreaSource::Osm) {
            Ask::Marked
        } else {
            match overpass::queries(&local.web_parts) {
                Ok(queries) if queries.is_empty() => Ask::Needless,
                Ok(queries) => Ask::Send(queries),
                Err(cause) => Ask::Refused(cause),
            }
        };
        Ok(Self { bfn, osm })
    }
}

/// The points of one box of the offline read.
const BOX_POINTS: usize = 50;

/// The margin of a box of the offline read in degrees, about 1 km, so an area at the edge of the
/// track stays in.
const BOX_MARGIN: f64 = 0.01;

/// What the offline file answers for a fetch, and what stays for the web services. Without an
/// offline file, the web services answer all.
#[derive(Debug, Default)]
struct Local {
    /// The BfN areas near the track, when the file holds the BfN copy and the BfN has no mark.
    bfn: Option<Vec<sections::Area>>,
    /// The cause that the BfN cannot answer: no copy in the file, and the web is off.
    bfn_refused: Option<String>,
    /// The OSM areas near the parts abroad inside the coverage.
    osm: Vec<sections::Area>,
    /// The parts abroad that Overpass answers.
    web_parts: Vec<Vec<Coordinate>>,
    /// The note of OSM parts that no source answers.
    osm_note: Option<String>,
}

impl Local {
    /// Reads the offline file `offline` along `lines`. A missing or broken file, or a failed
    /// read, leaves everything to the web services.
    fn read(offline: Option<&Source>, lines: &[Vec<Coordinate>], marked: &[AreaSource]) -> Self {
        let abroad = germany::abroad(lines);
        let web = |abroad| Self {
            web_parts: abroad,
            ..Self::default()
        };
        let Some((source, file)) = offline.and_then(|source| Some((source, source.open()?))) else {
            return web(abroad);
        };
        Self::from_file(
            &file,
            source.network_allowed(),
            (lines, abroad.clone()),
            marked,
        )
        .unwrap_or_else(|error| {
            tracing::warn!("read the offline areas: {error:#}");
            web(abroad)
        })
    }

    /// The answers of `file`. `network` is `true` when a web service may answer the rest.
    fn from_file(
        file: &Offline,
        network: bool,
        (lines, abroad): (&[Vec<Coordinate>], Vec<Vec<Coordinate>>),
        marked: &[AreaSource],
    ) -> anyhow::Result<Self> {
        let has_copy = file
            .meta()?
            .iter()
            .any(|(key, _)| key == offline::bfn::META_KEY);
        let mut local = Self::default();
        if !marked.contains(&AreaSource::Bfn) {
            if has_copy {
                local.bfn = Some(read(file, lines, AreaSource::Bfn)?);
            } else if !network {
                local.bfn_refused = Some(
                    "The offline file has no BfN areas, and offline.network is never. \
                     Run glisr data update."
                        .to_owned(),
                );
            }
        }
        let (inside, outside): (Vec<_>, Vec<_>) =
            abroad.into_iter().partition(|part| covered(file, part));
        if !marked.contains(&AreaSource::Osm) {
            local.osm = read(file, &inside, AreaSource::Osm)?;
            if network {
                local.web_parts = outside;
            } else if !outside.is_empty() {
                local.osm_note = Some(
                    "Parts of the track lie outside the offline data, so OSM areas can be \
                     missing there."
                        .to_owned(),
                );
            }
        }
        Ok(local)
    }
}

/// `true` when the sampled points of `part` lie inside the coverage of `file`.
/// shortcut: about 100 points per part, so a short gap in the coverage can pass; check every
/// point when a gap shows up.
fn covered(file: &Offline, part: &[Coordinate]) -> bool {
    let step = (part.len() / 100).max(1);
    part.iter()
        .step_by(step)
        .chain(part.last())
        .all(|at| file.covers(*at))
}

/// The areas of `source` in the offline file near `lines`, each area once.
fn read(
    file: &Offline,
    lines: &[Vec<Coordinate>],
    source: AreaSource,
) -> anyhow::Result<Vec<sections::Area>> {
    let mut areas: Vec<sections::Area> = Vec::new();
    for rect in lines
        .iter()
        .flat_map(|line| line.chunks(BOX_POINTS))
        .filter_map(boxed)
    {
        for area in file.areas(rect)? {
            if area.source == source && !areas.iter().any(|known| known.id == area.id) {
                areas.push(area);
            }
        }
    }
    Ok(areas)
}

/// The box of `points` with `BOX_MARGIN`, `None` without a point.
fn boxed(points: &[Coordinate]) -> Option<Rect<f64>> {
    let first = *points.first()?;
    let (low, high) = crate::tracks::stats::bounds(points.iter().copied(), first);
    Some(Rect::new(
        (low.longitude - BOX_MARGIN, low.latitude - BOX_MARGIN),
        (high.longitude + BOX_MARGIN, high.latitude + BOX_MARGIN),
    ))
}

/// What one source gave.
enum Answer {
    /// The areas, and the note of a complete answer.
    Areas {
        areas: Vec<sections::Area>,
        note: Option<String>,
    },
    /// The areas of the offline file, and the cause that a web service could not answer for the
    /// rest. The source gets no mark.
    Partial {
        areas: Vec<sections::Area>,
        note: String,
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
    offline: Option<&Source>,
) -> Result<Fetched, String> {
    let client = http::http_client(overpass::TIMEOUT).map_err(|error| format!("{error:#}"))?;
    let base = sites.bfn.clone();
    let offline = offline.cloned();
    // The simplification, the test against the outline of Germany and the read of the offline
    // file walk each point of a long track.
    let (lines, local, plan) = tokio::task::spawn_blocking(move || {
        let local = Local::read(offline.as_ref(), &lines, &marked);
        let plan = Plan::of(&base, &lines, &marked, &local);
        (lines, local, plan)
    })
    .await
    .map_err(|error| format!("plan the requests along the track: {error}"))?;
    let plan = plan?;
    let asked = usize::from(matches!(plan.bfn, Ask::Send(_)))
        + usize::from(matches!(plan.osm, Ask::Send(_)));
    let mut bfn = match plan.bfn {
        Ask::Marked => None,
        Ask::Needless => Some(Answer::none()),
        Ask::Refused(cause) => Some(Answer::refused(cause)),
        Ask::Send(filters) => Some(ask_bfn(&client, sites, &filters).await),
    };
    let mut osm = match plan.osm {
        Ask::Marked => None,
        Ask::Needless => Some(Answer::none()),
        Ask::Refused(cause) => Some(Answer::refused(cause)),
        Ask::Send(queries) => Some(ask_osm(&client, sites, &queries).await),
    };
    if let (Some(Answer::Areas { areas, .. }), Some(found)) = (&mut bfn, local.bfn) {
        areas.extend(found);
    }
    osm = osm.map(|answer| join_osm(answer, local.osm, local.osm_note));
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

/// Adds the offline OSM areas `found` to the web `answer`. The offline data wins: when the web
/// part fails, or `unasked` names parts that no service may answer, the offline areas stay as a
/// partial answer. Without an offline area, such a source fails, so the stored areas stay.
fn join_osm(answer: Answer, found: Vec<sections::Area>, unasked: Option<String>) -> Answer {
    match answer {
        Answer::Areas { mut areas, note } => {
            for area in found {
                if !areas.iter().any(|known| known.id == area.id) {
                    areas.push(area);
                }
            }
            match unasked {
                Some(cause) if areas.is_empty() => Answer::refused(cause),
                Some(note) => Answer::Partial { areas, note },
                None => Answer::Areas { areas, note },
            }
        }
        Answer::Failed { cause, .. } if !found.is_empty() => Answer::Partial {
            areas: found,
            note: format!("{cause} Only the offline areas are stored."),
        },
        other => other,
    }
}

/// The outcome of `answer`: its sections along `lines`, or its cause.
fn outcome(lines: &[Vec<Coordinate>], answer: Answer) -> Outcome {
    match answer {
        Answer::Areas { areas, note } => Outcome::Complete {
            sections: sections::sections(lines, &areas),
            note,
        },
        Answer::Partial { areas, note } => Outcome::Partial {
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
