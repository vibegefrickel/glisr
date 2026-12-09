//! The map pages: the head, the transport, the notes, the lower first map, the labels, the
//! caption and the profile with its scales.

use super::*;

#[test]
fn the_first_page_holds_the_head_both_ways_and_the_notes_above_a_lower_map() {
    let adventure = planned_with(Vec::new());
    let (there, back) = (trip("Ashford", "Fernhill"), trip("Fernhill", "Ashford"));
    let content = Content::of(&adventure, (Some(&there), Some(&back)));
    let pages = pages_of(&content, &sections(2));
    assert_eq!(
        pages.len(),
        2,
        "two map pages and no list page without POIs"
    );
    let first = &pages[0];
    let name = text(first, "Ridge Trail");
    assert!(name.bold && name.size > ROW_PT);
    // The way there on the left half, the way back on the right half, on the same line.
    let way_there = text(first, "There · Mon 18 May · Ashford → Fernhill");
    let way_back = text(first, "Back · Mon 18 May · Fernhill → Ashford");
    assert_eq!(way_there.y, way_back.y);
    assert!(near(way_there.x, MARGIN_MM));
    let half = (MAP_WIDTH_MM - COLUMN_GAP_MM) / 2.0;
    assert!((way_back.x - (MARGIN_MM + half + COLUMN_GAP_MM)).abs() < 1e-9);
    let arrival = texts(first)
        .into_iter()
        .filter(|text| text.string == "08:05")
        .map(right_of)
        .fold(0.0, f64::max);
    assert!(
        (arrival - (MARGIN_MM + MAP_WIDTH_MM)).abs() < 1e-6,
        "{arrival}"
    );
    // The notes across the page below both ways, then the map.
    let notes = text(first, "Notes");
    let note = text(first, "Water at the hut.");
    let legs = texts(first)
        .into_iter()
        .filter(|text| text.string.contains("Brookton"))
        .map(|text| text.y)
        .fold(0.0, f64::max);
    assert!(notes.y > legs && note.y > notes.y && near(note.x, MARGIN_MM));
    let (low, high) = (picture(first).unwrap(), picture(&pages[1]).unwrap());
    assert!(note.y < low.top, "the notes stay above the map");
    assert!(near(high.top, MARGIN_MM));
    assert!(low.top > high.top + 20.0, "{low:?}");
    assert!((low.top + low.height - (high.top + high.height)).abs() < 1e-9);
    assert!((low.height - content.first_map_mm()).abs() < 1e-9);
    // The second page holds only the map, its caption and its profile.
    assert!(
        texts(&pages[1])
            .iter()
            .all(|text| !text.string.starts_with("Ridge"))
    );
}

/// MOTIS names the first stop `START`. The sheet prints the place of the trip, and a walk shows
/// its minutes, as the Transport tab does.
#[test]
fn a_walk_from_the_start_shows_the_place_of_the_trip_and_its_minutes() {
    let adventure = planned_with(Vec::new());
    let mut there = trip("Ashford", "Fernhill");
    let at = |text: &str| text.parse::<Timestamp>().unwrap();
    there.itinerary.legs.insert(
        0,
        Leg {
            mode: "WALK".to_owned(),
            line: None,
            from: stop("START"),
            to: stop("Ashford Hbf"),
            departure: at("2026-05-18T06:02:00Z"),
            arrival: at("2026-05-18T06:10:00Z"),
        },
    );
    let content = Content::of(&adventure, (Some(&there), None));
    let first = &pages_of(&content, &sections(1))[0];
    assert!(
        texts(first)
            .iter()
            .all(|text| !text.string.contains("START"))
    );
    text(first, "Ashford → Ashford Hbf");
    text(first, "walk 8 min");
}

#[test]
fn a_first_page_without_transport_and_notes_has_the_taller_map() {
    let mut adventure = planned_with(Vec::new());
    adventure.notes.clear();
    let back = trip("Fernhill", "Ashford");
    let content = Content::of(&adventure, (None, Some(&back)));
    let pages = pages_of(&content, &sections(1));
    // A lone way back takes the left half.
    assert!(near(text(&pages[0], "Back ·").x, MARGIN_MM));
    assert!(texts(&pages[0]).iter().all(|text| text.string != "Notes"));
    let bare = Content::of(&adventure, (None, None));
    assert!(bare.first_map_mm() > content.first_map_mm());
    assert!((bare.first_map_mm() - (Content::map_mm() - HEAD_MM)).abs() < 1e-9);
}

#[test]
fn long_notes_fill_the_room_above_the_map_and_go_on_on_pages_of_their_own() {
    let mut adventure = planned_with(Vec::new());
    adventure.notes = (1..=200)
        .map(|number| format!("Line {number} of the notes."))
        .collect::<Vec<_>>()
        .join("\n");
    let content = Content::of(&adventure, (None, None));
    let pages = pages_of(&content, &sections(1));
    let map = picture(&pages[0]).unwrap();
    assert!(
        (map.height - 80.0).abs() < 1e-9,
        "the least height of the first map"
    );
    let lines = |page: &Page| {
        texts(page)
            .into_iter()
            .filter(|text| text.string.starts_with("Line "))
            .map(|text| (text.string.clone(), text.y))
            .collect::<Vec<_>>()
    };
    let first = lines(&pages[0]);
    assert!(!first.is_empty());
    assert!(
        first.iter().all(|(_, y)| *y < map.top),
        "{:?}",
        first.last()
    );
    // The rest follows the map page under its own heading, and no line is lost.
    text(&pages[1], "Notes (cont.)");
    let all: Vec<String> = pages.iter().flat_map(lines).map(|(line, _)| line).collect();
    assert_eq!(all.len(), 200);
    assert_eq!(
        all.last().map(String::as_str),
        Some("Line 200 of the notes.")
    );
    let bottom = MARGIN_MM + PAGE_MM;
    assert!(pages.iter().flat_map(lines).all(|(_, y)| y < bottom));
}

#[test]
fn the_labels_of_the_rows_stay_inside_the_map_and_the_section_wins() {
    let mut far = poi(PoiCategory::DrinkingWater, 50_000, Some("Far tap"));
    far.at = Coordinate {
        latitude: 51.5,
        longitude: 11.0,
    };
    // Two rows on one place: the row of the second section wins its page.
    let pois = vec![
        poi(PoiCategory::DrinkingWater, 1_000, Some("Hut tap")),
        poi(PoiCategory::Supermarket, 40_000, Some("Village shop")),
        far,
    ];
    let adventure = planned_with(pois);
    let content = Content::of(&adventure, (None, None));
    let pages = pages_of(&content, &sections(2));
    for (page, shown) in pages.iter().zip(["1", "2"]) {
        let map = picture(page).unwrap();
        let labels: Vec<Area> = page
            .marks
            .iter()
            .filter_map(|mark| match mark {
                Mark::Rectangle {
                    area,
                    fill: Some(_),
                    ..
                } => Some(*area),
                _ => None,
            })
            .collect();
        assert_eq!(labels.len(), 1, "one label on one place, none outside");
        assert!(labels[0].inside(map));
        let number = texts(page)
            .into_iter()
            .find(|text| near(text.size, LABEL_PT))
            .unwrap();
        assert_eq!(number.string, shown);
        assert!(number.bold);
    }
}

#[test]
fn the_caption_names_the_page_the_km_and_the_credit() {
    let adventure = planned_with(Vec::new());
    let content = Content::of(&adventure, (None, None));
    let pages = pages_of(&content, &sections(2));
    text(
        &pages[0],
        "1/2 · km 0.0–30.0 · © OpenStreetMap contributors",
    );
    text(&pages[1], "2/2 · km 30.0–60.0 · © OpenStreetMap");
    let one = pages_of(&content, &sections(1));
    text(&one[0], "km 0.0–60.0 · ©");
}

/// The points and the colour of a line.
type Stroke<'a> = (&'a [(f64, f64)], [u8; 3]);

#[test]
fn the_profile_has_round_scales_a_grid_and_the_water_as_ticks() {
    let pois = vec![
        poi(PoiCategory::DrinkingWater, 10_000, Some("Hut tap")),
        poi(PoiCategory::Spring, 45_000, None),
        poi(PoiCategory::Supermarket, 20_000, Some("Village shop")),
    ];
    let adventure = planned_with(pois);
    let content = Content::of(&adventure, (None, None));
    let pages = pages_of(&content, &sections(1));
    let page = &pages[0];
    let small: Vec<&str> = texts(page)
        .into_iter()
        .filter(|text| near(text.size, SMALL_PT))
        .map(|text| text.string.as_str())
        .collect();
    // 300 m to 800 m: steps of 200 m. 60 km: steps of 10 km.
    for label in ["200", "400", "600", "800", "0.0", "10.0", "30.0", "60.0"] {
        assert!(small.contains(&label), "{label} in {small:?}");
    }
    assert!(!small.contains(&"300"), "{small:?}");
    let lines: Vec<Stroke<'_>> = page
        .marks
        .iter()
        .filter_map(|mark| match mark {
            Mark::Line { points, color, .. } => Some((points.as_slice(), *color)),
            _ => None,
        })
        .collect();
    let grid = lines
        .iter()
        .filter(|(_, color)| *color == [0xcc; 3])
        .count();
    assert_eq!(grid, 4);
    let ticks: Vec<_> = lines
        .iter()
        .filter(|(_, color)| *color == [0x0a, 0x6b, 0xb3])
        .collect();
    assert_eq!(ticks.len(), 2, "one tick per water row");
    let curve = lines.iter().find(|(_, color)| *color == BLACK).unwrap();
    assert!(curve.0.len() > 100);
    // The ticks stand in a band under the curve.
    let lowest = curve.0.iter().map(|point| point.1).fold(0.0, f64::max);
    assert!(ticks.iter().all(|(points, _)| points[0].1 > lowest));
}

/// The first 20 km have no elevation: the curve starts at km 20 of the scale, and the top
/// label stands below its line, clear of the caption of the map.
#[test]
fn the_curve_starts_at_its_first_elevation_and_the_top_label_stays_below_its_line() {
    let adventure = planned_with(Vec::new());
    let content = Content::of(&adventure, (None, None));
    let sections = sections(1);
    let series = [(20_000.0, 300.0), (40_000.0, 800.0), (60_000.0, 350.0)];
    let pages = pages(&Sheet {
        content: &content,
        series: &series,
        sections: &sections,
        maps: &[None],
        zone: &TimeZone::UTC,
        advance: ADVANCE,
    });
    let page = &pages[0];
    let curve = page
        .marks
        .iter()
        .find_map(|mark| match mark {
            Mark::Line { points, color, .. } if *color == BLACK => Some(points),
            _ => None,
        })
        .unwrap();
    let third = MARGIN_MM + MAP_WIDTH_MM / 3.0;
    assert!((curve[0].0 - third).abs() < 1e-6, "{:?}", curve[0]);
    assert!((curve[curve.len() - 1].0 - (MARGIN_MM + MAP_WIDTH_MM)).abs() < 1e-6);
    let grid_top = page
        .marks
        .iter()
        .filter_map(|mark| match mark {
            Mark::Line { points, color, .. } if *color == [0xcc; 3] => Some(points[0].1),
            _ => None,
        })
        .fold(f64::MAX, f64::min);
    assert!(text(page, "800").y > grid_top);
    assert!(
        text(page, "800").y < text(page, "600").y,
        "the labels keep their order"
    );
}

#[test]
fn a_page_without_a_map_or_elevations_keeps_its_frame_and_says_so() {
    let adventure = planned_with(Vec::new());
    let content = Content::of(&adventure, (None, None));
    let sections = sections(1);
    let pages = pages(&Sheet {
        content: &content,
        series: &[],
        sections: &sections,
        maps: &[None],
        zone: &TimeZone::UTC,
        advance: ADVANCE,
    });
    let page = &pages[0];
    assert_eq!(picture(page), None);
    assert!(page.marks.iter().any(|mark| matches!(
        mark,
        Mark::Rectangle {
            fill: None,
            border,
            ..
        } if near(*border, FRAME_MM)
    )));
    text(page, "No elevations on this part.");
    text(page, "km 0.0–60.0");
}

#[test]
fn a_long_text_ends_with_an_ellipsis_in_its_room() {
    let canvas = Canvas::new(ADVANCE);
    let glyph = canvas.width(1, ROW_PT);
    assert_eq!(canvas.fit("abcdef", glyph * 6.0, ROW_PT), "abcdef");
    assert_eq!(canvas.fit("abcdef", glyph * 4.5, ROW_PT), "abc…");
    assert_eq!(canvas.fit("abcdef", 0.0, ROW_PT), "");
    assert_eq!(Canvas::new(0.0).fit("abcdef", 0.0, ROW_PT), "abcdef");
}
