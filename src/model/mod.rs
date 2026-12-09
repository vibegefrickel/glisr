//! The shared types of glisr: the ids and the links of the store, the closet, the lists and the
//! weights in `gear`, the places with their forecasts in `weather`, the adventures with their
//! tracks in `route`, and their trips by public transport in `trip`. `area` holds the protected
//! areas and `poi` the points of interest along a track. The types hold plain data. The store
//! fills the `Library` and the TUI reads it.

mod area;
mod gear;
mod poi;
mod route;
mod trip;
mod weather;

pub(crate) use area::{AreaClass, AreaMark, AreaSection, AreaSource, AreaWrite};
pub(crate) use gear::{
    Category, ClosetCategory, ClosetPlace, Flag, Flags, Grams, ImportReport, ImportRow, Item,
    ItemDraft, Library, List, ListKind, Measure, Row, RowPlace, Totals,
};
pub(crate) use poi::{Poi, PoiCategory, PoiGroup};
pub(crate) use route::{
    Activity, Adventure, AdventureId, AdventureMerge, AdventureSplit, AdventureTarget, Coordinate,
    DateRange, KeepPlanned, MapLayer, MergeSeen, NoteKind, Stats, Status, Track, TrackDraft,
    TrackKind, TrackSource, joined, ranges_of,
};
pub(crate) use trip::{
    Direction, Itinerary, Leg, Neighbours, TransitStop, Transport, TransportId, TransportKind,
    Trip, TripDraft, Way,
};
pub(crate) use weather::{
    Current, Day, Dropped, Fetched, Forecast, Hour, Place, PlaceId, with_region,
};

/// The id of an item in the closet, as SQLite gives it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct ItemId(pub(crate) i64);

/// The id of a list, as SQLite gives it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct ListId(pub(crate) i64);

/// The id of a category of a list, as SQLite gives it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct CategoryId(pub(crate) i64);

/// The id of a row of a list, as SQLite gives it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct RowId(pub(crate) i64);

/// The id of a category of the closet, as SQLite gives it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct ClosetCategoryId(pub(crate) i64);

/// The id of a link of a list or of an adventure, as SQLite gives it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct LinkId(pub(crate) i64);

/// A link of a list or of an adventure to the page of another service. An empty label shows the
/// host of the URL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Link {
    pub(crate) id: LinkId,
    pub(crate) label: String,
    pub(crate) url: String,
    pub(crate) position: u32,
}

impl Link {
    /// The label, or the host of the URL without `www.` for a link without a label.
    pub(crate) fn shown_label(&self) -> &str {
        if self.label.is_empty() {
            host(&self.url)
        } else {
            &self.label
        }
    }
}

/// The host of `url`: the text after `://` up to the first `/`, `?` or `#`, without `www.`. A
/// text without `://` is its own host.
pub(crate) fn host(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let host = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    host.strip_prefix("www.").unwrap_or(host)
}

/// The entry that a command names, so that `glisr export` and `glisr route` read a name and an
/// id alike: the one entry whose name is `query` without regard to case, else the entry with
/// the id `query`. `key` gives the name and the id of an entry. Two entries with one name are
/// an error that names both ids, with `plural` as the word of the entries. No entry is `None`.
pub(crate) fn find_named<'a, T>(
    entries: &'a [T],
    query: &str,
    plural: &str,
    key: impl Fn(&T) -> (&str, i64),
) -> anyhow::Result<Option<&'a T>> {
    let query = query.trim();
    let wanted = query.to_lowercase();
    let named: Vec<&T> = entries
        .iter()
        .filter(|entry| key(entry).0.trim().to_lowercase() == wanted)
        .collect();
    match named.as_slice() {
        [entry] => Ok(Some(entry)),
        [] => Ok(query
            .parse::<i64>()
            .ok()
            .and_then(|id| entries.iter().find(|entry| key(entry).1 == id))),
        several => {
            let ids: Vec<String> = several
                .iter()
                .map(|entry| key(entry).1.to_string())
                .collect();
            anyhow::bail!(
                "{} {plural} are named \"{query}\", use an id: {}",
                several.len(),
                ids.join(", ")
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_without_a_label_shows_the_host_of_its_url() {
        let mut link = Link {
            id: LinkId(1),
            label: String::new(),
            url: "https://www.outdooractive.com/en/route/123?share=1".to_owned(),
            position: 0,
        };
        assert_eq!(link.shown_label(), "outdooractive.com");
        "Route".clone_into(&mut link.label);
        assert_eq!(link.shown_label(), "Route");
    }

    #[test]
    fn the_host_stops_at_the_path_the_query_or_the_fragment() {
        assert_eq!(
            host("https://routeplanner.de/planner/#map=9"),
            "routeplanner.de"
        );
        assert_eq!(host("http://example.org?x=1"), "example.org");
        assert_eq!(host("https://example.org#top"), "example.org");
        assert_eq!(host("example.org/path"), "example.org");
        assert_eq!(host(""), "");
    }
}
