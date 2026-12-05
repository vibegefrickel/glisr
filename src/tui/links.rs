//! The links between the tabs: the request of a tab to show an entry of another tab, and the
//! short views of the packing lists and the adventures that the tabs share. The loop owns the
//! tabs, so it carries a request to the other tab and hands each tab the view of the other one.
//! Nothing here touches the store or the terminal.

use jiff::civil::Date;

use crate::model::{
    Adventure, AdventureId, Grams, Library, ListId, Place, Status, Totals, TrackKind,
};

/// A request of a tab to the loop: change to another tab and select an entry there.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Navigate {
    /// `gp`: the Gear tab selects the list.
    Gear(ListId),
    /// `gr`: the Routes tab selects the adventure.
    Routes(AdventureId),
    /// `gt`: the Transport tab selects the adventure.
    Transport(AdventureId),
    /// `gw`: the Weather tab selects the place, or adds it. With a day in the forecast, the
    /// Weather tab scrolls to that day.
    Weather { place: Place, day: Option<Date> },
}

/// A packing list as the Routes tab shows it: the name and the base weight.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PackingList {
    pub(crate) id: ListId,
    pub(crate) name: String,
    pub(crate) base: Grams,
    /// Only a template shows in the picker of the Packing list box, which links a copy of it.
    pub(crate) template: bool,
}

/// An adventure with a packing list, as the details of that list in the Gear tab show it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LinkedAdventure {
    pub(crate) id: AdventureId,
    pub(crate) name: String,
    pub(crate) status: Status,
    pub(crate) list: ListId,
}

/// The lists of the library in their order, each with its base weight, for the picker of the
/// Packing list box and the header of the Routes tab.
pub(crate) fn packing_lists(library: &Library) -> Vec<PackingList> {
    library
        .lists
        .iter()
        .map(|list| PackingList {
            id: list.id,
            name: list.name.clone(),
            base: Totals::of_list(list, library).base,
            template: list.template,
        })
        .collect()
}

/// The adventures that link a packing list, in the order of their ids.
pub(crate) fn linked_adventures(adventures: &[Adventure]) -> Vec<LinkedAdventure> {
    adventures
        .iter()
        .filter_map(|adventure| {
            Some(LinkedAdventure {
                id: adventure.id,
                name: adventure.name.clone(),
                status: adventure.status,
                list: adventure.list_id?,
            })
        })
        .collect()
}

/// The adventures of `links` that use the list `list`. One list can serve several trips.
pub(crate) fn adventures_of(links: &[LinkedAdventure], list: ListId) -> Vec<&LinkedAdventure> {
    links.iter().filter(|link| link.list == list).collect()
}

/// The place of the start point of `adventure`: the start of the planned track first, else the
/// start of the tracked track. The region of the adventure names a new place. `None` without a
/// track.
pub(crate) fn start_place(adventure: &Adventure) -> Option<Place> {
    let track = adventure
        .track(TrackKind::Planned)
        .or_else(|| adventure.track(TrackKind::Tracked))?;
    let start = track.stats.start;
    let mut place = Place::at(start.latitude, start.longitude);
    place.name = adventure
        .region
        .clone()
        .filter(|region| !region.trim().is_empty());
    Some(place)
}

/// `gw`: the start place of `adventure`, and the start of its range on `today` of a planned
/// adventure for the scroll of the forecast. `None` without a track.
pub(crate) fn weather_request(adventure: &Adventure, today: Date) -> Option<Navigate> {
    let place = start_place(adventure)?;
    let day = adventure
        .range_on(today)
        .map(|(start, _)| start)
        .filter(|_| adventure.status == Status::Planned);
    Some(Navigate::Weather { place, day })
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;
    use crate::{
        model::{Coordinate, MapLayer, Stats, Track},
        tui::gear::app::tests::library,
    };

    fn track(kind: TrackKind, latitude: f64) -> Track {
        let at = Coordinate {
            latitude,
            longitude: 11.0,
        };
        Track {
            kind,
            file_names: Vec::new(),
            areas: Vec::new(),
            area_marks: Vec::new(),
            pois: Vec::new(),
            stats: Stats {
                distance_m: 1000,
                ascent_m: 0,
                descent_m: 0,
                lowest_m: None,
                highest_m: None,
                total_s: None,
                moving_s: None,
                start: at,
                end: at,
                south_west: at,
                north_east: at,
            },
        }
    }

    fn adventure(id: i64, list: Option<i64>) -> Adventure {
        Adventure {
            id: AdventureId(id),
            name: format!("Trip {id}"),
            status: Status::Planned,
            start_date: Some(date(2026, 6, 14)),
            end_date: None,
            parts: Vec::new(),
            region: Some("Example Valley".to_owned()),
            notes: String::new(),
            post_notes: String::new(),
            links: Vec::new(),
            outdooractive_url: None,
            tracks: Vec::new(),
            map_layer: MapLayer::default(),
            activity: crate::model::Activity::default(),
            group: false,
            list_id: list.map(ListId),
        }
    }

    #[test]
    fn the_packing_lists_keep_their_order_and_carry_the_base_weight() {
        let library = library();
        let lists = packing_lists(&library);
        assert_eq!(lists.len(), library.lists.len());
        for (summary, list) in lists.iter().zip(&library.lists) {
            assert_eq!(summary.id, list.id);
            assert_eq!(summary.name, list.name);
            assert_eq!(summary.base, Totals::of_list(list, &library).base);
        }
        assert!(lists.iter().any(|list| list.base.value() > 0));
    }

    #[test]
    fn only_the_adventures_with_a_list_link_and_a_list_finds_each_of_its_adventures() {
        let adventures = [
            adventure(1, Some(7)),
            adventure(2, None),
            adventure(3, Some(7)),
            adventure(4, Some(8)),
        ];
        let links = linked_adventures(&adventures);
        let ids: Vec<i64> = links.iter().map(|link| link.id.0).collect();
        assert_eq!(ids, [1, 3, 4]);
        assert_eq!(links[0].name, "Trip 1");
        assert_eq!(links[0].status, Status::Planned);
        let of_seven: Vec<i64> = adventures_of(&links, ListId(7))
            .iter()
            .map(|link| link.id.0)
            .collect();
        assert_eq!(of_seven, [1, 3]);
        assert!(adventures_of(&links, ListId(9)).is_empty());
    }

    #[test]
    fn the_start_place_takes_the_planned_track_first_and_the_region_as_its_name() {
        let mut trip = adventure(1, None);
        assert_eq!(start_place(&trip), None);
        trip.tracks = vec![track(TrackKind::Tracked, 51.0)];
        let place = start_place(&trip).unwrap();
        assert_eq!((place.latitude, place.longitude), (51.0, 11.0));
        assert_eq!(place.name.as_deref(), Some("Example Valley"));
        assert!(!place.starred);
        trip.tracks = vec![
            track(TrackKind::Planned, 50.5),
            track(TrackKind::Tracked, 51.0),
        ];
        assert_eq!(start_place(&trip).unwrap().latitude, 50.5);
        trip.region = Some("  ".to_owned());
        assert_eq!(start_place(&trip).unwrap().name, None);
    }

    #[test]
    fn the_weather_request_carries_the_start_date_of_a_planned_adventure_only() {
        let mut trip = adventure(1, None);
        let today = date(2026, 6, 1);
        assert_eq!(weather_request(&trip, today), None);
        trip.tracks = vec![track(TrackKind::Planned, 50.5)];
        let Some(Navigate::Weather { place, day }) = weather_request(&trip, today) else {
            panic!("a request for the Weather tab");
        };
        assert_eq!(place.latitude, 50.5);
        assert_eq!(day, Some(date(2026, 6, 14)));
        // A trip in parts scrolls to the first part that ends today or later.
        trip.parts = vec![
            (date(2026, 5, 2), date(2026, 5, 3)),
            (date(2026, 6, 14), date(2026, 6, 15)),
        ];
        let Some(Navigate::Weather { day, .. }) = weather_request(&trip, today) else {
            panic!("a request for the Weather tab");
        };
        assert_eq!(day, Some(date(2026, 6, 14)));
        trip.status = Status::Done;
        let Some(Navigate::Weather { day, .. }) = weather_request(&trip, today) else {
            panic!("a request for the Weather tab");
        };
        assert_eq!(day, None);
    }
}
