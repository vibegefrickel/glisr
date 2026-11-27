//! The URL of brouter-web, the route planner in the browser. The format comes from the source of
//! brouter-web (2026-11-26):
//! `https://brouter.de/brouter-web/#map=<zoom>/<lat>/<lon>/standard&lonlats=<lon>,<lat>;<lon>,<lat>&profile=<profile>`.
//! The part `map=` needs all four parts. The coordinates have 6 decimals, the longitude first.

use crate::model::{Adventure, Coordinate, TrackKind};

/// The page of brouter-web.
const SITE: &str = "https://brouter.de/brouter-web/";
/// The zoom of the map: some kilometres around the centre.
const ZOOM: u8 = 12;
/// The base layer of the map, the last part of `map=`.
const LAYER: &str = "standard";

/// The URL that centres the map on `centre`, puts the `waypoints` on it and selects `profile`.
/// Without waypoints, the URL has no part `lonlats=`.
pub(crate) fn url(centre: Coordinate, waypoints: &[Coordinate], profile: &str) -> String {
    let mut url = format!(
        "{SITE}#map={ZOOM}/{:.6}/{:.6}/{LAYER}",
        centre.latitude, centre.longitude
    );
    if !waypoints.is_empty() {
        let lonlats: Vec<String> = waypoints
            .iter()
            .map(|point| format!("{:.6},{:.6}", point.longitude, point.latitude))
            .collect();
        url.push_str("&lonlats=");
        url.push_str(&lonlats.join(";"));
    }
    url.push_str("&profile=");
    url.push_str(profile);
    url
}

/// The URL of an adventure: the start and the end of the planned track, with the map on the
/// start. Without a planned track, the map centres on the start of the tracked track. Without a
/// track, `None`.
pub(crate) fn of_adventure(adventure: &Adventure, profile: &str) -> Option<String> {
    if let Some(track) = adventure.track(TrackKind::Planned) {
        let stats = track.stats;
        return Some(url(stats.start, &[stats.start, stats.end], profile));
    }
    let start = adventure.track(TrackKind::Tracked)?.stats.start;
    Some(url(start, &[], profile))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{AdventureId, MapLayer, Stats, Status, Track};

    const fn at(latitude: f64, longitude: f64) -> Coordinate {
        Coordinate {
            latitude,
            longitude,
        }
    }

    fn track(kind: TrackKind, start: Coordinate, end: Coordinate) -> Track {
        Track {
            kind,
            file_names: Vec::new(),
            areas: Vec::new(),
            stats: Stats {
                distance_m: 1000,
                ascent_m: 10,
                descent_m: 10,
                lowest_m: None,
                highest_m: None,
                total_s: None,
                moving_s: None,
                start,
                end,
                south_west: start,
                north_east: end,
            },
        }
    }

    fn adventure(tracks: Vec<Track>) -> Adventure {
        Adventure {
            id: AdventureId(1),
            name: "Ridge".to_owned(),
            status: Status::Planned,
            start_date: None,
            end_date: None,
            region: None,
            notes: String::new(),
            post_notes: String::new(),
            links: Vec::new(),
            outdooractive_url: None,
            tracks,
            map_layer: MapLayer::default(),
            list_id: None,
        }
    }

    #[test]
    fn the_url_has_the_map_the_waypoints_longitude_first_and_the_profile() {
        let url = url(
            at(50.1, 10.25),
            &[at(50.1, 10.25), at(-33.912_345_67, -70.000_000_4)],
            "hiking-mountain",
        );
        assert_eq!(
            url,
            "https://brouter.de/brouter-web/#map=12/50.100000/10.250000/standard\
             &lonlats=10.250000,50.100000;-70.000000,-33.912346&profile=hiking-mountain"
        );
    }

    #[test]
    fn a_url_without_waypoints_has_no_lonlats() {
        assert_eq!(
            url(at(51.3396, 12.3713), &[], "trekking"),
            "https://brouter.de/brouter-web/#map=12/51.339600/12.371300/standard&profile=trekking"
        );
    }

    #[test]
    fn the_planned_track_gives_its_start_and_end_and_the_tracked_track_its_start() {
        let planned = track(TrackKind::Planned, at(50.0, 10.0), at(50.5, 11.0));
        let tracked = track(TrackKind::Tracked, at(48.0, 9.0), at(48.5, 9.5));
        let both = adventure(vec![planned, tracked.clone()]);
        assert_eq!(
            of_adventure(&both, "fastbike"),
            Some(url(
                at(50.0, 10.0),
                &[at(50.0, 10.0), at(50.5, 11.0)],
                "fastbike"
            ))
        );
        let recorded = adventure(vec![tracked]);
        assert_eq!(
            of_adventure(&recorded, "fastbike"),
            Some(url(at(48.0, 9.0), &[], "fastbike"))
        );
        assert_eq!(of_adventure(&adventure(Vec::new()), "fastbike"), None);
    }
}
