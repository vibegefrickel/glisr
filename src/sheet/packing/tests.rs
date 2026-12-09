//! The checklist of a packing list: the head with the totals, the rows with their boxes, the
//! marks and the weights, the three columns, the `(cont.)` heading of a long category, and the
//! PDF on disk. The gear is invented.

use super::*;
use crate::model::{
    CategoryId, ClosetCategoryId, Flags, Grams, Item, ItemId, ListId, ListKind, RowId,
};

fn item(id: i64, name: &str, description: &str, grams: u32) -> Item {
    Item {
        id: ItemId(id),
        name: name.to_owned(),
        description: description.to_owned(),
        weight: Grams::new(grams),
        closet_category: ClosetCategoryId(1),
    }
}

fn row(id: i64, item: i64, qty: u32, flags: Flags) -> Row {
    Row {
        id: RowId(id),
        item: ItemId(item),
        position: u32::try_from(id).unwrap(),
        qty,
        flags,
    }
}

fn category(id: i64, name: &str, rows: Vec<Row>) -> Category {
    Category {
        id: CategoryId(id),
        name: name.to_owned(),
        position: u32::try_from(id).unwrap(),
        rows,
    }
}

/// A weekend list with a shelter, worn shoes and two gas cans, and its library.
fn weekend() -> (List, Library) {
    let worn = Flags {
        worn: true,
        ..Flags::default()
    };
    let consumable = Flags {
        consumable: true,
        ..Flags::default()
    };
    let list = List {
        id: ListId(4),
        name: "Weekend <Hut>".to_owned(),
        description: "Two nights in May".to_owned(),
        starred: false,
        template: false,
        kind: ListKind::Gear,
        position: 0,
        categories: vec![
            category(
                1,
                "Shelter",
                vec![row(1, 1, 1, Flags::default()), row(2, 2, 1, worn)],
            ),
            category(2, "Kitchen", vec![row(3, 3, 2, consumable)]),
        ],
        links: Vec::new(),
    };
    let library = Library {
        closet_categories: Vec::new(),
        items: vec![
            item(1, "Invented Tarp", "silnylon, 3 x 3 m", 480),
            item(2, "Trail shoes", "", 700),
            item(3, "Gas can", "", 230),
        ],
        lists: vec![list.clone()],
    };
    (list, library)
}

/// A list of `count` categories with `rows` rows each.
fn boxes(count: i64, rows: i64) -> (List, Library) {
    let (mut list, library) = weekend();
    let rows: Vec<Row> = (0..rows)
        .map(|index| row(10 + index, 1, 1, Flags::default()))
        .collect();
    list.categories = (0..count)
        .map(|index| category(10 + index, &format!("Box {index}"), rows.clone()))
        .collect();
    (list, library)
}

/// The advance of Menlo and of Berkeley Mono.
const ADVANCE: f64 = 0.6;

/// The texts of `page` in the order of the marks.
fn texts(page: &Page) -> Vec<&crate::sheet::layout::Text> {
    page.marks
        .iter()
        .filter_map(|mark| match mark {
            Mark::Text(text) => Some(text),
            _ => None,
        })
        .collect()
}

/// The first text of `page` that is `wanted`.
fn text<'a>(page: &'a Page, wanted: &str) -> &'a crate::sheet::layout::Text {
    texts(page)
        .into_iter()
        .find(|text| text.string == wanted)
        .unwrap_or_else(|| panic!("no text {wanted:?}"))
}

/// The heading `name` of a category on `page`: bold, unlike the name in the chart.
fn heading<'a>(page: &'a Page, name: &str) -> &'a crate::sheet::layout::Text {
    texts(page)
        .into_iter()
        .find(|text| text.bold && text.string == name)
        .unwrap_or_else(|| panic!("no heading {name:?}"))
}

/// The boxes to tick on `pages`: the boxes without a fill.
fn ticks(pages: &[Page]) -> usize {
    pages
        .iter()
        .flat_map(|page| &page.marks)
        .filter(|mark| matches!(mark, Mark::Rectangle { fill: None, .. }))
        .count()
}

/// The bars of the chart on `page`: the filled boxes.
fn bars(page: &Page) -> Vec<(Area, [u8; 3])> {
    page.marks
        .iter()
        .filter_map(|mark| match mark {
            Mark::Rectangle {
                area,
                fill: Some(color),
                ..
            } => Some((*area, *color)),
            _ => None,
        })
        .collect()
}

#[test]
fn the_sheet_shows_the_head_and_one_row_to_tick_per_item() {
    let (list, library) = weekend();
    let pages = pages(&list, &library, ADVANCE);
    assert_eq!(pages.len(), 1);
    let page = &pages[0];
    let name = text(page, "Weekend <Hut>");
    assert!(name.bold && name.size > ROW_PT);
    assert_eq!(text(page, "Two nights in May").color, GREY);
    let totals = texts(page)
        .into_iter()
        .find(|text| text.string.starts_with("1640 g total"))
        .unwrap();
    assert_eq!(
        totals.string,
        "1640 g total · 480 g base · 700 g worn · 460 g consumable · 4 items"
    );
    assert!(totals.y > name.y);
    assert_eq!(ticks(&pages), 3);
    heading(page, "Shelter");
    heading(page, "1180 g");
    let tarp = text(page, "Invented Tarp");
    let description = texts(page)
        .into_iter()
        .find(|text| text.string.starts_with("silny"))
        .unwrap();
    assert!(description.x > tarp.x && (description.y - tarp.y).abs() < 1e-9);
    assert_eq!(description.color, GREY);
    text(page, "worn");
    text(page, "2×");
    text(page, "cons");
    // The grams of a row end at the right edge of the column, the chart shows them first.
    let grams = texts(page)
        .into_iter()
        .rev()
        .find(|text| text.string == "460 g")
        .unwrap();
    let right = grams.x + grams.string.chars().count() as f64 * ADVANCE * ROW_PT * 25.4 / 72.0;
    assert!((right - (MARGIN_MM + column_mm())).abs() < 1e-9, "{right}");
}

#[test]
fn a_long_name_is_cut_and_the_grams_stay() {
    let (list, mut library) = weekend();
    library.items[0].name = "Invented Tarp ".repeat(12);
    let pages = pages(&list, &library, ADVANCE);
    let name = texts(&pages[0])
        .into_iter()
        .find(|text| text.string.starts_with("Invented Tarp"))
        .unwrap();
    assert!(name.string.ends_with('…'), "{}", name.string);
    text(&pages[0], "480 g");
    assert!(
        texts(&pages[0])
            .iter()
            .all(|text| !text.string.starts_with("silny"))
    );
}

#[test]
fn a_category_that_does_not_fit_its_page_starts_the_next_one_and_the_page_says_turn_over() {
    // The first page holds 76 lines under the head and the chart: two boxes of 31 lines and a
    // free line, but not the third box.
    let (list, library) = boxes(3, 30);
    let pages = pages(&list, &library, ADVANCE);
    assert_eq!(pages.len(), 2);
    for index in 0..2 {
        assert!((heading(&pages[0], &format!("Box {index}")).x - MARGIN_MM).abs() < 1e-9);
    }
    // The second page has no head, and the box starts at its top.
    let third = heading(&pages[1], "Box 2");
    assert!((third.x - MARGIN_MM).abs() < 1e-9);
    assert!(third.y < MARGIN_MM + LINE_MM);
    assert!(texts(&pages[1]).iter().all(|text| text.size <= ROW_PT));
    // Only a page before the last says that the list goes on, at its bottom right.
    let turn = text(&pages[0], TURN_OVER);
    let right = turn.x + turn.string.chars().count() as f64 * ADVANCE * ROW_PT * 25.4 / 72.0;
    assert!((right - (MARGIN_MM + column_mm())).abs() < 1e-9, "{right}");
    assert!(turn.y > MARGIN_MM + PAGE_MM - LINE_MM && turn.y < MARGIN_MM + PAGE_MM);
    assert!(texts(&pages[1]).iter().all(|text| text.string != TURN_OVER));
}

#[test]
fn a_long_category_goes_on_with_its_heading_and_no_row_is_cut() {
    let (list, library) = boxes(1, 200);
    let three = pages(&list, &library, ADVANCE);
    assert_eq!(three.len(), 3);
    let cont = three
        .iter()
        .flat_map(texts)
        .filter(|text| text.string == "Box 0 (cont.)")
        .count();
    assert_eq!(cont, 2);
    assert_eq!(ticks(&three), 200);
    // A list longer than two pages goes on to further pages.
    let (list, library) = boxes(10, 70);
    let long = pages(&list, &library, ADVANCE);
    assert!(long.len() > 2, "{}", long.len());
    assert_eq!(ticks(&long), 700);
    let bottom = MARGIN_MM + PAGE_MM;
    assert!(long.iter().flat_map(texts).all(|text| text.y < bottom));
}

#[test]
fn write_packing_puts_the_pdf_into_the_directory() {
    if crate::sheet::pdf::tests::menlo().is_none() {
        return;
    }
    let (list, library) = weekend();
    let dir = tempfile::tempdir().unwrap();
    let path = crate::sheet::write_packing(&list, &library, dir.path()).unwrap();
    assert_eq!(path, dir.path().join("list-4-weekend-hut.pdf"));
    let pdf = std::fs::read(&path).unwrap();
    assert!(pdf.starts_with(b"%PDF"));
    assert_eq!(crate::sheet::pdf::tests::page_count(&pdf), 1);
}

#[test]
fn the_chart_has_a_bar_per_category_in_its_colour_above_the_checklist() {
    let (mut list, library) = weekend();
    list.categories.push(category(3, "Empty", Vec::new()));
    let pages = pages(&list, &library, ADVANCE);
    let page = &pages[0];
    let bars = bars(page);
    assert_eq!(bars.len(), 2, "one bar per category with a weight");
    assert_eq!(bars[0].1, rgb(category_color(0)));
    assert_eq!(bars[1].1, rgb(category_color(1)));
    // Shelter 1180 g is the longest bar, Kitchen 460 g in proportion.
    let share = bars[1].0.width / bars[0].0.width;
    assert!((share - 460.0 / 1180.0).abs() < 1e-9, "{share}");
    assert!(bars[0].0.top < bars[1].0.top);
    let weights: Vec<&str> = texts(page)
        .into_iter()
        .filter(|text| text.string.ends_with(" g") && !text.bold)
        .map(|text| text.string.as_str())
        .collect();
    assert!(
        weights.starts_with(&["1180 g", "460 g", "0 g"]),
        "{weights:?}"
    );
    // The chart moves the first rows of the checklist down.
    let heading = heading(page, "Shelter");
    let chart_bottom = bars[1].0.top + bars[1].0.height;
    assert!(heading.y > chart_bottom + LINE_MM, "{}", heading.y);
    let (mut bare, _) = weekend();
    bare.categories.clear();
    assert_eq!(first_lines(&bare), HEAD_LINES);
    assert_eq!(first_lines(&list), HEAD_LINES + 4);
    assert_eq!(rgb(ratatui::style::Color::Red), BLACK);
}
