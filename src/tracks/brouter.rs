//! The URL of brouter-web, the route planner in the browser. The format comes from the source of
//! brouter-web (2026-11-26):
//! `https://brouter.de/brouter-web/#map=<zoom>/<lat>/<lon>/standard&lonlats=<lon>,<lat>;<lon>,<lat>&profile=<profile>`.
//! The part `map=` needs all four parts. The coordinates have 6 decimals, the longitude first.
//! The zoom fits the whole track into a browser window of about 1280×800 pixels.

use std::f64::consts::PI;

use crate::model::{Adventure, Coordinate, Stats, TrackKind};

/// The page of brouter-web.
const SITE: &str = "https://brouter.de/brouter-web/";
/// The zoom of the map around one point: some kilometres around the centre.
pub(crate) const POINT_ZOOM: u8 = 12;
/// The zooms that a track can get: a whole country, down to the streets.
const MIN_ZOOM: u8 = 5;
const MAX_ZOOM: u8 = 17;
/// The browser window that the zoom fits, in pixels: about 1280×800, less a margin of 10 % on
/// each side.
const VIEW_WIDTH: f64 = 1280.0 * 0.8;
const VIEW_HEIGHT: f64 = 800.0 * 0.8;
/// The side of a map tile of brouter-web at zoom 0, in pixels.
const TILE: f64 = 256.0;
/// The base layer of the map, the last part of `map=`.
const LAYER: &str = "standard";

/// The part of the map that `map=` shows: the centre and the zoom.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct View {
    pub(crate) centre: Coordinate,
    pub(crate) zoom: u8,
}

impl View {
    /// The map around one point.
    pub(crate) const fn at(centre: Coordinate) -> Self {
        Self {
            centre,
            zoom: POINT_ZOOM,
        }
    }

    /// The map that shows the box from `south_west` to `north_east` in the browser window, with
    /// the centre in the middle of the box. The highest zoom from 5 to 17 that fits wins. A box
    /// of one point keeps the zoom 12.
    pub(crate) fn fit(south_west: Coordinate, north_east: Coordinate) -> Self {
        let centre = Coordinate {
            latitude: f64::midpoint(south_west.latitude, north_east.latitude),
            longitude: f64::midpoint(south_west.longitude, north_east.longitude),
        };
        // The share of the width and of the height of the world map at zoom 0.
        let width = (north_east.longitude - south_west.longitude).abs() / 360.0;
        let height =
            (mercator(north_east.latitude) - mercator(south_west.latitude)).abs() / (2.0 * PI);
        if width == 0.0 && height == 0.0 {
            return Self::at(centre);
        }
        let zoom = (MIN_ZOOM..=MAX_ZOOM)
            .rev()
            .find(|&zoom| {
                let side = TILE * 2_f64.powi(i32::from(zoom));
                width * side <= VIEW_WIDTH && height * side <= VIEW_HEIGHT
            })
            .unwrap_or(MIN_ZOOM);
        Self { centre, zoom }
    }

    /// The map that shows the whole track of `stats`.
    fn of_track(stats: &Stats) -> Self {
        Self::fit(stats.south_west, stats.north_east)
    }
}

/// The y of the Web Mercator projection at the latitude, in radians of the world map.
fn mercator(latitude: f64) -> f64 {
    (PI / 4.0 + latitude.to_radians() / 2.0).tan().ln()
}

/// The URL that shows the map of `view`, puts the `waypoints` on it and selects `profile`.
/// Without waypoints, the URL has no part `lonlats=`.
pub(crate) fn url(view: View, waypoints: &[Coordinate], profile: &str) -> String {
    let View { centre, zoom } = view;
    let mut url = format!(
        "{SITE}#map={zoom}/{:.6}/{:.6}/{LAYER}",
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
/// whole planned track. Without a planned track, the map shows the whole tracked track. Without
/// a track, `None`.
pub(crate) fn of_adventure(adventure: &Adventure, profile: &str) -> Option<String> {
    if let Some(track) = adventure.track(TrackKind::Planned) {
        let stats = track.stats;
        return Some(url(
            View::of_track(&stats),
            &[stats.start, stats.end],
            profile,
        ));
    }
    let stats = adventure.track(TrackKind::Tracked)?.stats;
    Some(url(View::of_track(&stats), &[], profile))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{AdventureId, MapLayer, Status, Track};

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
            area_marks: Vec::new(),
            pois: Vec::new(),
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
            parts: Vec::new(),
            region: None,
            notes: String::new(),
            post_notes: String::new(),
            links: Vec::new(),
            outdooractive_url: None,
            tracks,
            map_layer: MapLayer::default(),
            activity: crate::model::Activity::default(),
            group: false,
            list_id: None,
        }
    }

    #[test]
    fn the_url_has_the_map_the_waypoints_longitude_first_and_the_profile() {
        let url = url(
            View::at(at(50.1, 10.25)),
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
            url(View::at(at(51.3396, 12.3713)), &[], "trekking"),
            "https://brouter.de/brouter-web/#map=12/51.339600/12.371300/standard&profile=trekking"
        );
    }

    #[test]
    fn one_point_keeps_the_zoom_12() {
        assert_eq!(
            View::fit(at(51.3, 12.4), at(51.3, 12.4)),
            View::at(at(51.3, 12.4))
        );
    }

    #[test]
    fn the_zoom_fits_the_box_and_the_centre_is_its_middle() {
        // About 7 km by 5.5 km near Leipzig.
        let small = View::fit(at(51.0, 12.3), at(51.05, 12.4));
        assert_eq!(small.zoom, 13);
        assert!((small.centre.latitude - 51.025).abs() < 1e-9);
        assert!((small.centre.longitude - 12.35).abs() < 1e-9);
        // A long trail of about 120 km by 80 km.
        assert_eq!(View::fit(at(50.3, 10.0), at(51.0, 11.7)).zoom, 9);
        // A narrow box of 900 km from south to north: the height decides.
        assert_eq!(View::fit(at(47.0, 10.0), at(55.0, 10.01)).zoom, 6);
    }

    #[test]
    fn the_zoom_stays_from_5_to_17() {
        assert_eq!(View::fit(at(35.0, -10.0), at(70.0, 40.0)).zoom, 5);
        assert_eq!(View::fit(at(51.0, 12.0), at(51.000_1, 12.000_1)).zoom, 17);
        // A box that crosses the equator and the zero meridian in reversed order fits too.
        assert_eq!(View::fit(at(0.5, 0.5), at(-0.5, -0.5)).zoom, 9);
    }

    #[test]
    fn the_planned_track_gives_its_start_and_end_and_the_tracked_track_its_box() {
        let planned = track(TrackKind::Planned, at(50.0, 10.0), at(50.5, 11.0));
        let tracked = track(TrackKind::Tracked, at(48.0, 9.0), at(48.5, 9.5));
        let both = adventure(vec![planned, tracked.clone()]);
        assert_eq!(
            of_adventure(&both, "fastbike").as_deref(),
            Some(
                "https://brouter.de/brouter-web/#map=10/50.250000/10.500000/standard\
                 &lonlats=10.000000,50.000000;11.000000,50.500000&profile=fastbike"
            )
        );
        let recorded = adventure(vec![tracked]);
        assert_eq!(
            of_adventure(&recorded, "fastbike"),
            Some(url(
                View::fit(at(48.0, 9.0), at(48.5, 9.5)),
                &[],
                "fastbike"
            ))
        );
        assert_eq!(of_adventure(&adventure(Vec::new()), "fastbike"), None);
    }
}
