//! The HTML of the sheet: one page per section, the head, the map with the numbers, the profile
//! with its scales, the lists of each section in their order and uncut, the transport and the
//! notes on the last page, and the escape of the texts. The adventure, the POIs and the trips
//! are invented.

use jiff::civil::date;

use super::*;
use crate::{
    map::tiles::share_of,
    model::{Coordinate, Itinerary, Leg, PoiCategory, TrackKind, TransitStop},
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

/// A map centred on the POIs of `poi`, at zoom 12.
fn map() -> MapFile {
    let centre = share_of(Coordinate {
        latitude: 50.9,
        longitude: 10.3,
    });
    MapFile {
        file: "1-ridge-trail-1.png".to_owned(),
        frame: MapFrame::around(centre, 12, 1.0, (1600, 860)),
        credit: "© OpenStreetMap contributors".to_owned(),
    }
}

fn html_of(content: &Content<'_>, sections: &[Section]) -> String {
    let maps = vec![Some(map()); sections.len()];
    html(&Sheet {
        content,
        series: &SERIES,
        sections,
        maps: &maps,
        zone: &TimeZone::UTC,
    })
}

/// The pages of `html`, in their order.
fn pages(html: &str) -> Vec<&str> {
    html.split("<section class=\"page\">").skip(1).collect()
}

#[test]
fn the_map_pages_come_first_and_the_first_page_holds_the_head_the_transport_and_the_notes() {
    let adventure = ridge();
    let way = there();
    let content = Content::of(&adventure, (Some(&way), Some(&way)));
    let html = html_of(&content, &sections(2));
    assert!(html.contains("@page { size: A4; margin: 12mm }"), "{html}");
    let pages = pages(&html);
    assert_eq!(pages.len(), 2, "two map pages, no list page without POIs");
    let first = pages[0];
    assert!(first.contains("<b>Ridge Trail</b>"), "{first}");
    assert!(first.contains("60.0 km"), "the planned track: {first}");
    assert!(
        !first.contains("Sunrise") && !first.contains("First day"),
        "{first}"
    );
    // There and back side by side, the notes below them across the page, then the map.
    let top = first.find("<div class=\"top\">").unwrap();
    let back = first.find("<h3>Back · Mon 18 May").unwrap();
    let notes = first.find("<h3>Notes</h3>").unwrap();
    let map = first.find("<div class=\"map\"").unwrap();
    assert!(top < back && back < notes && notes < map, "{first}");
    assert!(
        first.contains("1/2 · km 0.0–30.0 · © OpenStreetMap contributors"),
        "{first}"
    );
    assert!(!pages[1].contains("<b>Ridge Trail</b>"), "{}", pages[1]);
    assert!(pages[1].contains("2/2 · km 30.0–60.0"), "{}", pages[1]);
    // The first map is lower than the others, under the head, the transport and the notes.
    assert!(content.first_map_mm() < Content::map_mm());
    assert!(
        first.contains(&format!("height:{:.1}mm", content.first_map_mm())),
        "{first}"
    );
    assert!(pages[1].contains(&format!("height:{:.1}mm", Content::map_mm())));
    assert!(
        !html.contains("Post-trip") && !html.contains("<a "),
        "{html}"
    );
}

#[test]
fn the_list_pages_follow_the_maps_with_every_row_in_its_order() {
    let mut pois: Vec<Poi> = (0..60)
        .map(|index| poi(PoiCategory::Spring, 500 + index * 900, None))
        .collect();
    // Two taps 100 m apart share a row, a sight takes a number but prints no row.
    pois.push(poi(PoiCategory::WaterTap, 2_000, Some("Hoftap")));
    pois.push(poi(PoiCategory::WaterTap, 2_100, Some("Brunnen")));
    pois.push(poi(PoiCategory::Viewpoint, 2_200, Some("Aussicht")));
    let mut bakery = poi(PoiCategory::Bakery, 12_400, Some("Bäckerei <Ost>"));
    bakery.opening_hours = Some("Mo-Sa 06:00-12:00".to_owned());
    bakery.off_m = 1_400;
    pois.push(bakery);
    pois.extend((0..90).map(|index| poi(PoiCategory::Shelter, 300 + index * 600, None)));
    pois.sort_by_key(|poi| poi.at_m);
    let adventure = planned_with(pois);
    let content = Content::of(&adventure, (None, None));
    let html = html_of(&content, &sections(1));
    let pages = pages(&html);
    assert!(
        !pages[0].contains("<h3>Water</h3>"),
        "the map page has no list"
    );
    let lists = pages[1..].concat();
    assert!(!lists.contains("more"), "no list is cut: {lists}");
    assert_eq!(lists.matches("spring</span>").count(), 60, "{lists}");
    assert_eq!(lists.matches("shelter</span>").count(), 90, "{lists}");
    assert!(lists.contains("2× tap</span> Hoftap, Brunnen"), "{lists}");
    assert!(
        !lists.contains("Aussicht") && !lists.contains("Sights"),
        "{lists}"
    );
    assert!(lists.contains("Bäckerei &lt;Ost&gt;"), "{lists}");
    assert!(!lists.contains("Mo-Sa"), "no opening hours: {lists}");
    assert!(
        lists.contains("<span class=\"dim far\">1.4 km</span>"),
        "a far row names its distance: {lists}"
    );
    assert!(!lists.contains("120 m"), "a near row does not: {lists}");
    let order: Vec<usize> = [
        "<h3>Water</h3>",
        "<h3>Water gaps</h3>",
        "<h3>Food and resupply</h3>",
        "<h3>Stay and go</h3>",
    ]
    .iter()
    .map(|heading| {
        lists
            .find(heading)
            .unwrap_or_else(|| panic!("{heading}: {lists}"))
    })
    .collect();
    assert!(order.windows(2).all(|pair| pair[0] < pair[1]), "{order:?}");
    // The numbers count the rows of every group along the track, the sight too.
    let row = lists
        .split("<div class=\"r\">")
        .find(|row| row.contains("Hoftap"))
        .unwrap();
    assert!(row.contains("<span class=\"n\">"), "{row}");
}

#[test]
fn a_list_that_runs_onto_a_new_page_repeats_its_heading() {
    let pois: Vec<Poi> = (0..300)
        .map(|index| poi(PoiCategory::Shelter, 100 + index * 400, None))
        .collect();
    let adventure = planned_with(pois);
    let content = Content::of(&adventure, (None, None));
    let html = html_of(&content, &sections(1));
    let pages = pages(&html);
    // 300 rows of 74 lines per column, 2 columns per page: three list pages.
    assert_eq!(pages.len(), 4, "{html}");
    assert!(
        pages[2].starts_with(
            "<div class=\"columns\"><div class=\"column\"><h3>Stay and go (cont.)</h3>"
        )
    );
    assert_eq!(html.matches("shelter</span>").count(), 300);
    for page in &pages[1..] {
        assert!(
            page.matches("<div class=\"column\">").count() <= 2,
            "{page}"
        );
    }
}

#[test]
fn the_map_labels_the_rows_inside_it_and_the_profile_has_both_scales() {
    let mut far = poi(PoiCategory::Spring, 40_000, None);
    far.at = Coordinate {
        latitude: 52.0,
        longitude: 12.0,
    };
    let adventure = planned_with(vec![poi(PoiCategory::Spring, 10_000, None), far]);
    let content = Content::of(&adventure, (None, None));
    let html = html_of(&content, &sections(1));
    // The first spring lies in the middle of the map, the second far outside.
    assert!(
        html.contains("<span class=\"label\" style=\"left:50.00%;top:50.00%\">1</span>"),
        "{html}"
    );
    assert!(!html.contains("\">2</span></div>"), "{html}");
    assert!(html.contains("<polyline"), "{html}");
    assert!(
        html.contains("<span class=\"y\""),
        "the elevation scale: {html}"
    );
    assert!(html.contains(">800</span>"), "{html}");
    assert!(html.contains("<span class=\"x\""), "the km scale: {html}");
    assert_eq!(
        html.matches("stroke=\"#0a6bb3\"").count(),
        2,
        "two water ticks: {html}"
    );
    assert_eq!(content.pins().len(), 2);
}

#[test]
fn a_page_without_a_map_or_elevations_keeps_its_frame_and_says_so() {
    let mut adventure = ridge();
    adventure.start_date = Some(date(2026, 5, 18));
    let content = Content::of(&adventure, (None, None));
    let one = sections(1);
    let html = html(&Sheet {
        content: &content,
        series: &[],
        sections: &one,
        maps: &[None],
        zone: &TimeZone::UTC,
    });
    assert!(
        html.contains("<div class=\"map\" style=\"height:"),
        "{html}"
    );
    assert!(html.contains("No elevations on this part."), "{html}");
}

#[test]
fn escape_covers_the_characters_of_html() {
    assert_eq!(
        escape("a & b < c > \"d\" 'e'"),
        "a &amp; b &lt; c &gt; &quot;d&quot; &#39;e&#39;"
    );
}
