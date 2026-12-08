//! The HTML of the sheet: the two pages, the front, the lists of the back with their caps, the
//! transport and the escape of the texts. The adventure, the POIs and the trips are invented.

use jiff::civil::date;

use super::*;
use crate::{
    model::{
        AreaClass, AreaSource, Coordinate, Itinerary, Leg, PoiCategory, TrackKind, TransitStop,
    },
    tui::routes::app::tests::adventures,
};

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

/// The way there: a regional train and a bus, on Mon 18 May 2026.
fn there() -> Trip {
    let at = |text: &str| text.parse::<Timestamp>().unwrap();
    Trip {
        origin: "Ashford".to_owned(),
        destination: "Fernhill".to_owned(),
        itinerary: Itinerary {
            departure: at("2026-05-18T06:12:00Z"),
            arrival: at("2026-05-18T08:05:00Z"),
            transfers: 1,
            legs: vec![
                Leg {
                    mode: "REGIONAL_RAIL".to_owned(),
                    line: Some("RE 16".to_owned()),
                    from: stop("Ashford Hbf"),
                    to: stop("Brookton"),
                    departure: at("2026-05-18T06:12:00Z"),
                    arrival: at("2026-05-18T07:20:00Z"),
                },
                Leg {
                    mode: "BUS".to_owned(),
                    line: None,
                    from: stop("Brookton"),
                    to: stop("Fernhill"),
                    departure: at("2026-05-18T07:35:00Z"),
                    arrival: at("2026-05-18T08:05:00Z"),
                },
            ],
        },
        fetched_at: at("2026-05-01T10:00:00Z"),
    }
}

fn html_of(adventure: &Adventure, trips: (Option<&Trip>, Option<&Trip>)) -> String {
    let series = [(0.0, 300.0), (30_000.0, 800.0), (60_000.0, 350.0)];
    html(&Sheet {
        adventure,
        series: &series,
        trips,
        map: Some(("1-ridge-trail.png", "© basemap.de / BKG 2026")),
        zone: &TimeZone::UTC,
        sun_zone: &TimeZone::UTC,
    })
}

#[test]
fn the_sheet_has_two_a4_pages_with_the_front_first() {
    let adventure = ridge();
    let html = html_of(&adventure, (None, None));
    assert!(html.contains("@page { size: A4; margin: 0 }"), "{html}");
    assert!(html.contains("font: 7.5pt/1.3 'Berkeley Mono'"), "{html}");
    assert_eq!(html.matches("<section class=\"page\">").count(), 2);
    let (front, back) = html.split_once("</section>").unwrap();
    assert!(front.contains("<h1>Ridge Trail</h1>"), "{front}");
    assert!(front.contains("60.0 km"), "the planned track: {front}");
    assert!(front.contains("Sunrise "), "{front}");
    assert!(front.contains("src=\"1-ridge-trail.png\""), "{front}");
    assert!(front.contains("© basemap.de / BKG 2026"), "{front}");
    assert!(front.contains("<polyline"), "{front}");
    assert!(front.contains("300–800 m"), "{front}");
    assert!(
        front.contains("The second spring is dry in summer."),
        "{front}"
    );
    // The sheet is for the time before the trip: no notes after it and no links.
    assert!(
        !html.contains("Post-trip") && !html.contains("<a "),
        "{html}"
    );
    assert!(
        !back.contains("Water"),
        "a list without rows has no heading: {back}"
    );
}

#[test]
fn the_back_lists_the_water_the_food_and_the_areas_with_their_caps() {
    let mut adventure = ridge();
    // A trip before its start: only the planned track.
    adventure
        .tracks
        .retain(|track| track.kind == TrackKind::Planned);
    let planned = adventure
        .tracks
        .iter_mut()
        .find(|track| track.kind == TrackKind::Planned)
        .unwrap();
    planned.pois = (0..35)
        .map(|index| poi(PoiCategory::Spring, 1000 + index * 1000, None))
        .collect();
    let mut bakery = poi(PoiCategory::Bakery, 12_400, Some("Bäckerei <Ost>"));
    bakery.opening_hours = Some("Mo-Sa 06:00-12:00".to_owned());
    planned.pois.push(bakery);
    planned.areas = vec![AreaSection {
        source: AreaSource::Bfn,
        class: AreaClass::Naturschutzgebiet,
        name: "Invented Moor".to_owned(),
        area_id: "1".to_owned(),
        from_m: 41_200,
        to_m: 44_000,
    }];
    let html = html_of(&adventure, (None, None));
    assert!(html.contains("<h2>Water</h2>"), "{html}");
    assert!(html.contains("… 5 more"), "{html}");
    assert!(html.contains("Bäckerei &lt;Ost&gt;"), "{html}");
    assert!(html.contains("Mo-Sa 06:00-12:00"), "{html}");
    assert!(html.contains("41.2–44.0"), "{html}");
    assert!(!html.contains("night"), "{html}");
    // The springs come every km until 35 km, so only the rest of the track is a gap.
    assert!(html.contains("35.0–60.0"), "{html}");
    assert!(html.contains("25.0 km without water"), "{html}");
    // Each spring is a blue tick in the profile.
    assert_eq!(html.matches("stroke=\"#0a6bb3\"").count(), 35);
}

#[test]
fn the_water_gaps_stop_at_their_cap() {
    let mut adventure = ridge();
    let planned = adventure
        .tracks
        .iter_mut()
        .find(|track| track.kind == TrackKind::Planned)
        .unwrap();
    planned.stats.distance_m = 200_000;
    // A spring every 6 km gives 33 gaps of 6 km and more.
    planned.pois = (1..=33)
        .map(|index| poi(PoiCategory::Spring, index * 6000, None))
        .collect();
    adventure
        .tracks
        .retain(|track| track.kind == TrackKind::Planned);
    let html = html_of(&adventure, (None, None));
    assert!(html.contains("6.0 km to the first water"), "{html}");
    assert_eq!(html.matches("without water").count(), 11, "{html}");
    assert!(html.contains("… 21 more"), "{html}");
}

#[test]
fn with_both_tracks_the_lists_take_the_pois_of_the_tracked_track() {
    let mut adventure = ridge();
    let tracked = adventure
        .tracks
        .iter_mut()
        .find(|track| track.kind == TrackKind::Tracked)
        .unwrap();
    tracked.pois = vec![poi(PoiCategory::Spring, 20_000, Some("Quelle"))];
    let html = html_of(&adventure, (None, None));
    assert!(html.contains("Quelle"), "{html}");
    // The km of the recording do not fit the profile of the plan, so no tick.
    assert!(!html.contains("stroke=\"#0a6bb3\""), "{html}");
}

#[test]
fn the_transport_shows_each_ride_with_its_times() {
    let adventure = ridge();
    let way = there();
    let html = html_of(&adventure, (Some(&way), None));
    assert!(
        html.contains("<h2>There · Mon 18 May · Ashford → Fernhill</h2>"),
        "{html}"
    );
    assert!(html.contains("Ashford Hbf → Brookton"), "{html}");
    assert!(html.contains("06:12"), "{html}");
    assert!(html.contains("RE 16"), "{html}");
    assert!(
        html.contains(">bus<"),
        "a ride without a line shows its mode: {html}"
    );
    assert!(!html.contains("Back ·"), "{html}");
}

#[test]
fn a_sheet_without_a_map_or_elevations_leaves_them_out() {
    let mut adventure = ridge();
    adventure.start_date = Some(date(2026, 5, 18));
    adventure.notes = String::new();
    let html = html(&Sheet {
        adventure: &adventure,
        series: &[],
        trips: (None, None),
        map: None,
        zone: &TimeZone::UTC,
        sun_zone: &TimeZone::UTC,
    });
    assert!(!html.contains("class=\"map\""), "{html}");
    assert!(!html.contains("<svg"), "{html}");
    assert!(!html.contains("<h2>Notes</h2>"), "{html}");
}

#[test]
fn escape_covers_the_characters_of_html() {
    assert_eq!(
        escape("a & b < c > \"d\" 'e'"),
        "a &amp; b &lt; c &gt; &quot;d&quot; &#39;e&#39;"
    );
}
