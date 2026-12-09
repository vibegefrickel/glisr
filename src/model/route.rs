//! The types of the Routes tab: `Adventure`, its tracks and their stats. An adventure has at
//! most one planned track and at most one tracked track.

use jiff::civil::Date;

use super::{AreaSection, AreaSource, Link, ListId, ListKind, Poi};

/// The id of an adventure, as SQLite gives it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct AdventureId(pub(crate) i64);

/// `planned` until the trip happened. The import of a tracked track sets `done`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Status {
    Planned,
    Done,
}

impl Status {
    /// Gives the stable key of the store.
    pub(crate) const fn key(self) -> &'static str {
        match self {
            Self::Planned => "planned",
            Self::Done => "done",
        }
    }

    /// Finds the status of a store key. The `CHECK` of the table allows no other key.
    pub(crate) fn from_key(key: &str) -> Option<Self> {
        [Self::Planned, Self::Done]
            .into_iter()
            .find(|status| status.key() == key)
    }
}

/// The planned track comes from a route planner. The tracked track is the recording of the trip.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum TrackKind {
    Planned,
    Tracked,
}

impl TrackKind {
    /// Both kinds, planned first.
    pub(crate) const ALL: [Self; 2] = [Self::Planned, Self::Tracked];

    /// Gives the stable key of the store, which is also the word in the texts.
    pub(crate) const fn key(self) -> &'static str {
        match self {
            Self::Planned => "planned",
            Self::Tracked => "tracked",
        }
    }

    /// Finds the kind of a store key. The `CHECK` of the table allows no other key.
    pub(crate) fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.key() == key)
    }
}

/// The service that wrote the GPX file, from its `creator` attribute.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TrackSource {
    Brouter,
    Outdooractive,
    Other,
}

impl TrackSource {
    /// Gives the stable key of the store.
    pub(crate) const fn key(self) -> &'static str {
        match self {
            Self::Brouter => "brouter",
            Self::Outdooractive => "outdooractive",
            Self::Other => "other",
        }
    }

    /// `BRouter` writes `BRouter-1.7.8`, Outdooractive writes `outdooractive - http://...`.
    pub(crate) fn of_creator(creator: Option<&str>) -> Self {
        let creator = creator.unwrap_or_default().to_lowercase();
        if creator.contains("brouter") {
            Self::Brouter
        } else if creator.contains("outdooractive") {
            Self::Outdooractive
        } else {
            Self::Other
        }
    }
}

/// A point on the earth in degrees.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Coordinate {
    pub(crate) latitude: f64,
    pub(crate) longitude: f64,
}

/// The stats of a track, calculated one time at the import.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Stats {
    pub(crate) distance_m: u32,
    pub(crate) ascent_m: u32,
    pub(crate) descent_m: u32,
    /// `None` for a track without elevations.
    pub(crate) lowest_m: Option<i32>,
    pub(crate) highest_m: Option<i32>,
    /// The time from the first to the last point of each segment, summed. Only a tracked
    /// track with timestamps has it.
    pub(crate) total_s: Option<u32>,
    /// The time between the points with a speed of 1 km/h or more.
    pub(crate) moving_s: Option<u32>,
    pub(crate) start: Coordinate,
    pub(crate) end: Coordinate,
    /// The south-west corner of the bounding box.
    pub(crate) south_west: Coordinate,
    /// The north-east corner of the bounding box.
    pub(crate) north_east: Coordinate,
}

/// A track of an adventure without its GPX file. The store loads the file only on request.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Track {
    pub(crate) kind: TrackKind,
    /// The names of the imported files, the first file first.
    pub(crate) file_names: Vec<String>,
    pub(crate) stats: Stats,
    /// The protected areas along the track, by the metre of their start. Empty until the first
    /// fetch, and after a fetch that found none.
    pub(crate) areas: Vec<AreaSection>,
    /// The sources whose areas of the track are complete, the BfN first. The automatic fetch
    /// asks only the other sources.
    pub(crate) area_marks: Vec<AreaSource>,
    /// The POIs along the track, by the metre of their closest point. Empty until the first
    /// fetch, and after a fetch that found none.
    pub(crate) pois: Vec<Poi>,
}

/// The two texts of an adventure that the user writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NoteKind {
    /// The notes before the trip.
    Before,
    /// The notes after the trip.
    After,
}

/// One entry of the Routes tab.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Adventure {
    pub(crate) id: AdventureId,
    pub(crate) name: String,
    pub(crate) status: Status,
    /// The span of all date ranges: the first start and the last end.
    pub(crate) start_date: Option<Date>,
    pub(crate) end_date: Option<Date>,
    /// The date ranges of a trip in 2 or more parts, sorted. Empty for a trip in one range.
    /// Read the ranges through `Adventure::ranges`.
    pub(crate) parts: Vec<DateRange>,
    /// The closest name of the start, from Nominatim.
    pub(crate) region: Option<String>,
    /// The notes before the trip.
    pub(crate) notes: String,
    /// The notes after the trip.
    pub(crate) post_notes: String,
    /// The links to the pages of other services, in their order.
    pub(crate) links: Vec<Link>,
    /// The page of the planned tour on outdooractive.com. `oa` opens it.
    pub(crate) outdooractive_url: Option<String>,
    /// The planned track first, then the tracked track.
    pub(crate) tracks: Vec<Track>,
    /// The tile layer of the map. `zm` cycles it.
    pub(crate) map_layer: MapLayer,
    /// The packing list of the trip. The Packing list box links it. One list can serve several
    /// adventures.
    pub(crate) list_id: Option<ListId>,
    /// How the trip moves. `t` cycles it.
    pub(crate) activity: Activity,
    /// `true` for a trip with other people, `false` for a solo trip. `:group` toggles it.
    pub(crate) group: bool,
}

/// The first and the last day of one range. One day has the same first and last day.
pub(crate) type DateRange = (Date, Date);

impl Adventure {
    /// The one order of the adventure lists: the planned ones by the start date (no date last),
    /// then the done ones, the latest first. `adventure` reads the adventure of an item.
    pub(crate) fn sorted_groups<'a, T>(
        items: impl IntoIterator<Item = T>,
        adventure: impl Fn(&T) -> &'a Self,
    ) -> (Vec<T>, Vec<T>) {
        let (mut planned, mut done): (Vec<T>, Vec<T>) = items
            .into_iter()
            .partition(|item| adventure(item).status == Status::Planned);
        planned.sort_by_key(|item| {
            let start = adventure(item).start_date;
            (start.is_none(), start)
        });
        done.sort_by_key(|item| std::cmp::Reverse(adventure(item).start_date));
        (planned, done)
    }

    /// The track of `kind`, if the adventure has one.
    pub(crate) fn track(&self, kind: TrackKind) -> Option<&Track> {
        self.tracks.iter().find(|track| track.kind == kind)
    }

    /// The track of the plan: the planned track if the adventure has one, else the tracked track.
    /// The start point of `gw`, `gt`, the forecast and the regions comes from it, and the sheet
    /// shows it.
    pub(crate) fn plan_track(&self) -> Option<&Track> {
        self.track(TrackKind::Planned)
            .or_else(|| self.track(TrackKind::Tracked))
    }

    /// The track on top: the tracked track if the adventure has one, else the planned track. The
    /// map draws it over the other track, and the POIs and the areas belong to it.
    pub(crate) fn top_track(&self) -> Option<TrackKind> {
        [TrackKind::Tracked, TrackKind::Planned]
            .into_iter()
            .find(|&kind| self.track(kind).is_some())
    }

    /// The date ranges in their order (`ranges_of`).
    pub(crate) fn ranges(&self) -> Vec<DateRange> {
        ranges_of(&self.parts, self.start_date, self.end_date)
    }

    /// The range of the forecast and the transport on `today`: the first range that ends today
    /// or later, else the last range.
    pub(crate) fn range_on(&self, today: Date) -> Option<DateRange> {
        let ranges = self.ranges();
        ranges
            .iter()
            .find(|(_, end)| *end >= today)
            .or_else(|| ranges.last())
            .copied()
    }
}

/// The date ranges of an adventure: the parts, else the one range of the span, else none. A
/// start without an end reads as one day. The model and the store share this rule.
pub(crate) fn ranges_of(
    parts: &[DateRange],
    start: Option<Date>,
    end: Option<Date>,
) -> Vec<DateRange> {
    if !parts.is_empty() {
        return parts.to_vec();
    }
    start
        .map(|start| (start, end.unwrap_or(start)))
        .into_iter()
        .collect()
}

/// Sorts the ranges and joins each range that overlaps or touches the one before it. A gap of one
/// free day or more keeps two ranges apart. The merge and the import share this rule.
pub(crate) fn joined(mut ranges: Vec<DateRange>) -> Vec<DateRange> {
    ranges.sort();
    let mut joined: Vec<DateRange> = Vec::new();
    for (start, end) in ranges {
        match joined.last_mut() {
            Some(last) if start <= last.1.tomorrow().unwrap_or(last.1) => last.1 = last.1.max(end),
            _ => joined.push((start, end)),
        }
    }
    joined
}

/// How an adventure moves: on foot, by bike, or fast and light on foot.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Activity {
    #[default]
    Hike,
    Bike,
    Fastpack,
}

impl Activity {
    /// Every activity, in the order of `t`.
    pub(crate) const ALL: [Self; 3] = [Self::Hike, Self::Bike, Self::Fastpack];

    /// Gives the stable key of the store, which is also the word in the texts.
    pub(crate) const fn key(self) -> &'static str {
        match self {
            Self::Hike => "hike",
            Self::Bike => "bike",
            Self::Fastpack => "fastpack",
        }
    }

    /// Finds the activity of a store key. The `CHECK` of the table allows no other key.
    pub(crate) fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|activity| activity.key() == key)
    }

    /// The list kind of the activity, so an adventure and its packing list share one icon.
    pub(crate) const fn list_kind(self) -> ListKind {
        match self {
            Self::Hike => ListKind::Hike,
            Self::Bike => ListKind::Bike,
            Self::Fastpack => ListKind::Fastpack,
        }
    }

    /// `t`: the next activity, then the first one again.
    pub(crate) const fn next(self) -> Self {
        match self {
            Self::Hike => Self::Bike,
            Self::Bike => Self::Fastpack,
            Self::Fastpack => Self::Hike,
        }
    }
}

/// The tile layer of the map: OSM Standard by default, CyclOSM for bikepacking, and the
/// topographic TopPlusOpen of the BKG for Europe.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub(crate) enum MapLayer {
    #[default]
    OsmStandard,
    CyclOsm,
    TopPlusOpen,
}

impl MapLayer {
    /// Every layer, in the order of `zm`.
    pub(crate) const ALL: [Self; 3] = [Self::OsmStandard, Self::CyclOsm, Self::TopPlusOpen];

    /// The keys of the retired layers. The maintainer retired the second one, the grey map of
    /// basemap.de, on 2026-12-09. The store reads a retired key as the default layer, and the
    /// trim of the tile cache erases their directories.
    pub(crate) const RETIRED_KEYS: [&str; 2] = ["opentopomap", "basemapde"];

    /// Gives the stable key of the store, which is also the directory of the tile cache.
    pub(crate) const fn key(self) -> &'static str {
        match self {
            Self::OsmStandard => "osm",
            Self::CyclOsm => "cyclosm",
            Self::TopPlusOpen => "topplus",
        }
    }

    /// Finds the layer of a store key. A retired key gives the default layer.
    pub(crate) fn from_key(key: &str) -> Option<Self> {
        if Self::RETIRED_KEYS.contains(&key) {
            return Some(Self::default());
        }
        Self::ALL.into_iter().find(|layer| layer.key() == key)
    }

    /// The name in the texts of the screen.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::OsmStandard => "OSM Standard",
            Self::CyclOsm => "CyclOSM",
            Self::TopPlusOpen => "TopPlusOpen",
        }
    }

    /// The highest zoom level of the server, at most `map::tiles::MAX_ZOOM`. TopPlusOpen answers
    /// zoom 19 with the status 400 (2026-12-09).
    pub(crate) const fn max_zoom(self) -> u8 {
        match self {
            Self::OsmStandard | Self::CyclOsm => 19,
            Self::TopPlusOpen => 18,
        }
    }

    /// `zm`: the next layer, then the first one again.
    pub(crate) const fn next(self) -> Self {
        match self {
            Self::OsmStandard => Self::CyclOsm,
            Self::CyclOsm => Self::TopPlusOpen,
            Self::TopPlusOpen => Self::OsmStandard,
        }
    }
}

/// The adventure that takes an imported track.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum AdventureTarget {
    /// A new adventure with this name.
    New(String),
    Existing(AdventureId),
}

/// An imported track, ready for the store.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TrackDraft {
    pub(crate) kind: TrackKind,
    pub(crate) source: TrackSource,
    pub(crate) file_names: Vec<String>,
    /// The GPX file as the store keeps it.
    pub(crate) gpx: Vec<u8>,
    pub(crate) stats: Stats,
    /// The date ranges of a tracked track with timestamps: one per segment, joined.
    pub(crate) days: Vec<DateRange>,
    /// The closest name of the start. A planned track sets the region of its adventure, and a
    /// tracked track only fills a missing region.
    pub(crate) region: Option<String>,
    /// The page of the track on outdooractive.com, from the metadata of the file.
    pub(crate) link: Option<String>,
}

/// The planned track that a merge keeps when both adventures have one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum KeepPlanned {
    /// The default: the adventure that stays keeps its own planned track.
    Into,
    From,
}

/// The merge of the adventure `from` into the adventure `into`, ready for the store.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct AdventureMerge {
    /// The adventure that goes away.
    pub(crate) from: AdventureId,
    /// The adventure that stays and takes the parts of `from`.
    pub(crate) into: AdventureId,
    /// The kinds of the tracks that move from `from` to `into`. Each replaces the track of
    /// `into` of the same kind.
    pub(crate) moves: Vec<TrackKind>,
    /// The tracked track with the segments of both, which replaces the tracked track of `into`.
    pub(crate) joined: Option<TrackDraft>,
    pub(crate) notes: String,
    pub(crate) post_notes: String,
    pub(crate) start_date: Option<Date>,
    pub(crate) end_date: Option<Date>,
    /// The date ranges of a merged trip in 2 or more parts, as `Adventure::parts`.
    pub(crate) parts: Vec<DateRange>,
    pub(crate) status: Status,
    /// The rows of `from` that the plan read.
    pub(crate) seen_from: MergeSeen,
    /// The rows of `into` that the plan read.
    pub(crate) seen_into: MergeSeen,
}

/// The rows of one adventure that a merge plan reads: the kinds of its tracks with their file
/// names and the hashes of their files, the notes, the dates and the status. When the rows
/// changed after the read, the store refuses the merge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MergeSeen {
    /// The name, because SQLite gives the id of a removed adventure to the next new one. `None`
    /// skips the check, as a bare id does in `Shown`.
    pub(crate) name: Option<String>,
    /// The kinds of the tracks in the order planned, tracked, each with its file names.
    pub(crate) tracks: Vec<(TrackKind, Vec<String>)>,
    /// The hash of the stored GPX file of each kind, in the same order. A new import of a known
    /// file name keeps the file names, so only the hash shows it.
    pub(crate) file_hashes: Vec<(TrackKind, u64)>,
    pub(crate) notes: String,
    pub(crate) post_notes: String,
    pub(crate) start_date: Option<Date>,
    pub(crate) end_date: Option<Date>,
    pub(crate) parts: Vec<DateRange>,
    pub(crate) status: Status,
}

impl MergeSeen {
    /// The rows of `adventure` as the caller has them in memory. The memory has no GPX files, so
    /// the caller adds `file_hashes` from the store.
    pub(crate) fn of(adventure: &Adventure) -> Self {
        Self {
            name: Some(adventure.name.clone()),
            tracks: TrackKind::ALL
                .into_iter()
                .filter_map(|kind| Some((kind, adventure.track(kind)?.file_names.clone())))
                .collect(),
            file_hashes: Vec::new(),
            notes: adventure.notes.clone(),
            post_notes: adventure.post_notes.clone(),
            start_date: adventure.start_date,
            end_date: adventure.end_date,
            parts: adventure.parts.clone(),
            status: adventure.status,
        }
    }

    /// Whether the adventure had a track of `kind` at the read.
    pub(crate) fn has(&self, kind: TrackKind) -> bool {
        self.tracks.iter().any(|(seen, _)| *seen == kind)
    }
}

/// The split of one track out of the adventure `from` into a new adventure, ready for the store.
/// The POIs, the areas and their marks belong to the track, so they move with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AdventureSplit {
    /// The adventure that keeps the other track.
    pub(crate) from: AdventureId,
    /// The kind of the track that moves.
    pub(crate) kind: TrackKind,
    pub(crate) name: String,
    pub(crate) status: Status,
    /// The date ranges of the new adventure, sorted and joined.
    pub(crate) ranges: Vec<DateRange>,
    /// The hash of the GPX file of the moved track at the read of the plan.
    pub(crate) file_hash: u64,
    /// The status of `from` after the split.
    pub(crate) remaining_status: Status,
    /// The Outdooractive page of `from` names the moved track, so it moves too.
    pub(crate) moves_page: bool,
    /// The status of `from` at the read of the plan. The split writes `remaining_status` over
    /// it, so a status that changed since then stops the split.
    pub(crate) seen_status: Status,
    /// The Outdooractive page of `from` at the read of the plan, because `moves_page` depends
    /// on it.
    pub(crate) seen_page: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_map_layer_reads_its_own_key_and_gm_cycles_the_layers() {
        for layer in MapLayer::ALL {
            assert_eq!(MapLayer::from_key(layer.key()), Some(layer));
            assert_eq!(layer.next().next().next(), layer);
            assert_ne!(layer.next(), layer);
            assert!(!layer.name().is_empty());
        }
        let cycle: Vec<MapLayer> =
            std::iter::successors(Some(MapLayer::default()), |layer| Some(layer.next()))
                .take(3)
                .collect();
        assert_eq!(cycle, MapLayer::ALL);
        assert_eq!(MapLayer::from_key("satellite"), None);
        assert_eq!(MapLayer::from_key("basemapde"), Some(MapLayer::OsmStandard));
        assert_eq!(MapLayer::default(), MapLayer::OsmStandard);
    }

    #[test]
    fn an_activity_reads_its_own_key_cycles_and_maps_to_its_list_kind() {
        let cycle: Vec<Activity> =
            std::iter::successors(Some(Activity::default()), |activity| Some(activity.next()))
                .take(4)
                .collect();
        assert_eq!(
            cycle,
            [
                Activity::Hike,
                Activity::Bike,
                Activity::Fastpack,
                Activity::Hike
            ]
        );
        let keys = Activity::ALL.map(Activity::key);
        assert_eq!(keys, ["hike", "bike", "fastpack"]);
        for activity in Activity::ALL {
            assert_eq!(Activity::from_key(activity.key()), Some(activity));
            // The list kind of the same name gives the icon, so an adventure and its list match.
            assert_eq!(activity.list_kind().key(), activity.key());
        }
        assert_eq!(Activity::from_key("canoe"), None);
    }

    #[test]
    fn a_retired_layer_reads_as_the_default_layer() {
        assert_eq!(
            MapLayer::from_key("opentopomap"),
            Some(MapLayer::OsmStandard)
        );
        for key in MapLayer::RETIRED_KEYS {
            assert!(MapLayer::ALL.iter().all(|layer| layer.key() != key));
        }
    }
}
