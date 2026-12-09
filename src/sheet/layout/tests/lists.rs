//! The list pages: two columns of the same width, the order of the lists, rows of one uncut line,
//! the distance of a far row, and the `(cont.)` heading on a new page.

use super::*;

/// The list pages of `adventure`: the pages after its one map page.
fn list_pages(adventure: &Adventure) -> Vec<Page> {
    let content = Content::of(adventure, (None, None));
    pages_of(&content, &sections(1)).split_off(1)
}

/// The headings of `pages` in the order of the pages, the columns and the lines.
fn headings(pages: &[Page]) -> Vec<String> {
    let mut found: Vec<(usize, i64, i64, String)> = Vec::new();
    for (index, page) in pages.iter().enumerate() {
        for text in texts(page) {
            if text.bold && near(text.size, ROW_PT) && text.string.parse::<u32>().is_err() {
                let x = tuilibr::cells::trunc_to_i64(text.x);
                let y = tuilibr::cells::trunc_to_i64(text.y * 100.0);
                found.push((index, x, y, text.string.clone()));
            }
        }
    }
    found.sort();
    found.into_iter().map(|(_, _, _, text)| text).collect()
}

#[test]
fn the_lists_follow_in_their_order_in_two_columns_of_the_same_width() {
    // 100 shops fill more than one column.
    let mut pois: Vec<Poi> = (0..100)
        .map(|index| poi(PoiCategory::Supermarket, 500 * index, Some("Shop")))
        .collect();
    pois.push(poi(PoiCategory::DrinkingWater, 30_500, Some("Hut tap")));
    pois.push(poi(PoiCategory::Shelter, 30_700, Some("Ridge hut")));
    pois.push(poi(PoiCategory::Peak, 30_900, Some("Summit")));
    let adventure = planned_with(pois);
    let pages = list_pages(&adventure);
    assert_eq!(pages.len(), 1);
    assert_eq!(
        headings(&pages),
        ["Water", "Water gaps", "Food and resupply", "Stay and go"]
    );
    let page = &pages[0];
    assert!(texts(page).iter().all(|text| near(text.size, ROW_PT)));
    let lefts: Vec<f64> = texts(page)
        .into_iter()
        .filter(|text| text.bold)
        .map(|text| text.x)
        .collect();
    let column = (MAP_WIDTH_MM - COLUMN_GAP_MM) / 2.0;
    // The headings start at the left edge of the two columns, a column width and a gap apart.
    assert!(lefts.contains(&MARGIN_MM));
    assert!(lefts.contains(&(MARGIN_MM + column + COLUMN_GAP_MM)));
    // Sights print no list.
    assert!(texts(page).iter().all(|text| text.string != "Summit"));
    let length = text(page, "30.5 km");
    assert!(near(text(page, "to the first water").y, length.y));
}

#[test]
fn a_row_cuts_only_its_names_and_shows_its_distance_from_the_track() {
    let names = "Long Name ".repeat(12);
    let mut far = poi(PoiCategory::DrinkingWater, 2_000, Some(names.trim()));
    far.off_m = 1_300;
    let mut close_by = poi(PoiCategory::DrinkingWater, 9_000, Some("Hut tap"));
    close_by.off_m = 150;
    let mut meadow = poi(PoiCategory::Spring, 15_000, Some("Meadow spring"));
    meadow.off_m = 450;
    let mut second = meadow.clone();
    second.osm_id = "node/second".to_owned();
    second.at_m = 15_100;
    let distant = poi(PoiCategory::DrinkingWater, 1_234_000, Some("Last tap"));
    let adventure = planned_with(vec![far, close_by, meadow, second, distant]);
    let pages = list_pages(&adventure);
    let page = &pages[0];
    let column_right = MARGIN_MM + (MAP_WIDTH_MM - COLUMN_GAP_MM) / 2.0;
    let distance = text(page, "1.3 km");
    assert!((right_of(distance) - column_right).abs() < 1e-9);
    let cut = text(page, "Long Name");
    assert!(cut.string.ends_with('…'), "{}", cut.string);
    assert!(right_of(cut) <= distance.x);
    let number = texts(page)
        .into_iter()
        .find(|text| text.string == "1")
        .unwrap();
    assert!(number.bold);
    text(page, "2.0");
    // A near row shows its distance too, a row of two its count and the nearest distance.
    let near_row = text(page, "Hut tap");
    assert!(near(text(page, "150 m").y, near_row.y));
    text(page, "2× spring");
    text(page, "450 m");
    text(page, "Meadow spring, Meadow spr");
    // A km of 1000 or more keeps a free character after the number of its row.
    let number = texts(page)
        .into_iter()
        .find(|text| text.string == "4")
        .unwrap();
    let km = text(page, "1234.0");
    assert!(
        km.x >= right_of(number) + ADVANCE * ROW_PT * PT_MM - 1e-9,
        "{}",
        km.x
    );
}

#[test]
fn the_columns_of_a_short_track_take_only_the_room_of_its_widest_row() {
    let adventure = planned_with(vec![poi(PoiCategory::DrinkingWater, 2_000, Some("Tap"))]);
    let pages = list_pages(&adventure);
    let page = &pages[0];
    let number = texts(page)
        .into_iter()
        .find(|text| text.string == "1")
        .unwrap();
    // The number takes one character and the widest km `60.0` of the gap to the end takes four,
    // with one free character after each column.
    let glyph = ADVANCE * ROW_PT * PT_MM;
    let km_right = right_of(number) + 5.0 * glyph;
    assert!(near(right_of(text(page, "2.0")), km_right));
    // The two gaps, 0–2 km and 2–60 km, line up: the start km ends in the km column, and the end
    // km and the length follow in columns of the same width.
    assert!(near(right_of(text(page, "0.0")), km_right));
    assert!(near(text(page, "– 2.0").x, km_right));
    assert!(near(text(page, "–60.0").x, km_right));
    assert!(near(text(page, " 2.0 km").x, text(page, "58.0 km").x));
}

#[test]
fn a_list_that_runs_onto_a_new_page_repeats_its_heading() {
    // 300 rows of water, each its own row: about two columns of 78 lines are one page.
    let pois: Vec<Poi> = (0..300)
        .map(|index| poi(PoiCategory::DrinkingWater, 400 * index, Some("Tap")))
        .collect();
    let adventure = planned_with(pois);
    let pages = list_pages(&adventure);
    assert_eq!(pages.len(), 2);
    assert_eq!(
        headings(&pages),
        ["Water", "Water (cont.)", "Water gaps"],
        "a new column on the same page repeats no heading"
    );
    // No row is cut: every number shows.
    let numbers = pages
        .iter()
        .flat_map(texts)
        .filter(|text| text.bold && text.string.parse::<u32>().is_ok())
        .count();
    assert_eq!(numbers, 300);
    // Every row stays inside the content box.
    let bottom = PAPER_MM.1 - MARGIN_MM;
    assert!(pages.iter().flat_map(texts).all(|text| text.y < bottom));
}

#[test]
fn a_sheet_without_pois_has_no_list_page() {
    let adventure = planned_with(Vec::new());
    assert!(list_pages(&adventure).is_empty());
}
