//! The pages of the sheet: the map pages with the head, the transport, the notes, the labels and
//! the profile, and the list pages. The adventure, the POIs and the trips are invented.

mod lists;
mod maps;

use super::*;
use crate::{
    map::tiles::share_of,
    model::{Adventure, Coordinate, Itinerary, Leg, Poi, PoiCategory, TrackKind, TransitStop},
    tui::routes::app::tests::adventures,
};

/// The advance of Menlo and of Berkeley Mono: 0.6 of the font size.
pub(crate) const ADVANCE: f64 = 0.6;

/// Ridge Trail of the fixtures of the Routes tab: dated, with notes and both tracks.
fn ridge() -> Adventure {
    adventures().remove(0)
}

fn poi(category: PoiCategory, at_m: u32, name: Option<&str>) -> Poi {
    Poi {
        osm_id: format!("node/{at_m}"),
        category,
        name: name.map(str::to_owned),
        at: Coordinate {
            latitude: 50.9,
            longitude: 10.3,
        },
        at_m,
        off_m: 120,
        opening_hours: None,
        tags: std::collections::BTreeMap::new(),
    }
}

fn stop(name: &str) -> TransitStop {
    TransitStop {
        name: name.to_owned(),
        platform: None,
        point: None,
    }
}

/// A way from `origin` to `destination`: a regional train and a bus, on Mon 18 May 2026.
fn trip(origin: &str, destination: &str) -> Trip {
    let at = |text: &str| text.parse::<Timestamp>().unwrap();
    Trip {
        neighbours: crate::model::Neighbours::default(),
        origin: origin.to_owned(),
        destination: destination.to_owned(),
        itinerary: Itinerary {
            departure: at("2026-05-18T06:12:00Z"),
            arrival: at("2026-05-18T08:05:00Z"),
            transfers: 1,
            legs: vec![
                Leg {
                    mode: "REGIONAL_RAIL".to_owned(),
                    line: Some("RE 16".to_owned()),
                    from: stop(&format!("{origin} Hbf")),
                    to: stop("Brookton"),
                    departure: at("2026-05-18T06:12:00Z"),
                    arrival: at("2026-05-18T07:20:00Z"),
                },
                Leg {
                    mode: "BUS".to_owned(),
                    line: None,
                    from: stop("Brookton"),
                    to: stop(destination),
                    departure: at("2026-05-18T07:35:00Z"),
                    arrival: at("2026-05-18T08:05:00Z"),
                },
            ],
        },
        fetched_at: at("2026-05-01T10:00:00Z"),
    }
}

/// The planned track of 60 km with its elevations.
const SERIES: [(f64, f64); 3] = [(0.0, 300.0), (30_000.0, 800.0), (60_000.0, 350.0)];

/// Ridge Trail with only its planned track and `pois` on it, as before the trip.
fn planned_with(pois: Vec<Poi>) -> Adventure {
    let mut adventure = ridge();
    adventure
        .tracks
        .retain(|track| track.kind == TrackKind::Planned);
    adventure.tracks[0].pois = pois;
    adventure
}

/// `count` sections of the same length over the 60 km.
fn sections(count: usize) -> Vec<Section> {
    let step = 60_000.0 / count as f64;
    (0..count)
        .map(|index| Section {
            from_m: step * index as f64,
            to_m: step * (index + 1) as f64,
        })
        .collect()
}

/// A map centred on 50.9° N, 10.3° E, at zoom 12.
fn map() -> Map {
    let centre = share_of(Coordinate {
        latitude: 50.9,
        longitude: 10.3,
    });
    Map {
        frame: MapFrame::around(centre, 12, 1.0, (1600, 860)),
        credit: "© OpenStreetMap contributors".to_owned(),
    }
}

/// The pages of `content` over `sections`, each with a map.
fn pages_of(content: &Content<'_>, sections: &[Section]) -> Vec<Page> {
    let maps = vec![Some(map()); sections.len()];
    pages(&Sheet {
        content,
        series: &SERIES,
        sections,
        maps: &maps,
        zone: &TimeZone::UTC,
        advance: ADVANCE,
    })
}

/// The texts of `page` in the order of the marks.
pub(crate) fn texts(page: &Page) -> Vec<&Text> {
    page.marks
        .iter()
        .filter_map(|mark| match mark {
            Mark::Text(text) => Some(text),
            _ => None,
        })
        .collect()
}

/// The first text of `page` that starts with `start`.
fn text<'a>(page: &'a Page, start: &str) -> &'a Text {
    texts(page)
        .into_iter()
        .find(|text| text.string.starts_with(start))
        .unwrap_or_else(|| {
            let all: Vec<&str> = texts(page)
                .iter()
                .map(|text| text.string.as_str())
                .collect();
            panic!("no text {start:?} in {all:?}")
        })
}

/// The right edge of `text` at the advance of the tests.
fn right_of(text: &Text) -> f64 {
    text.x + text.string.chars().count() as f64 * ADVANCE * text.size * PT_MM
}

/// `true` when `a` and `b` differ by less than a nanometre.
fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

/// The area of the map picture of `page`.
fn picture(page: &Page) -> Option<Area> {
    page.marks.iter().find_map(|mark| match mark {
        Mark::Picture { area, .. } => Some(*area),
        _ => None,
    })
}

#[test]
fn a_box_lies_inside_another_and_overlaps_a_third() {
    let outer = Area {
        left: 0.0,
        top: 0.0,
        width: 10.0,
        height: 10.0,
    };
    let inner = Area {
        left: 2.0,
        top: 2.0,
        width: 3.0,
        height: 3.0,
    };
    let beside = Area { left: 5.0, ..inner };
    assert!(inner.inside(outer) && !outer.inside(inner));
    assert!(inner.overlaps(outer));
    assert!(!inner.overlaps(beside), "boxes that touch share no space");
}
