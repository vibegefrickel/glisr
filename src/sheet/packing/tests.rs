//! The sheet of a packing list: the head with the totals, the rows with their boxes, the marks
//! and the weights, and the back for a long list. The gear is invented.

use super::*;
use crate::model::{
    CategoryId, ClosetCategoryId, Flags, Grams, Item, ItemId, ListId, ListKind, Row, RowId,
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

#[test]
fn the_sheet_shows_the_totals_and_one_row_to_tick_per_item() {
    let (list, library) = weekend();
    let html = html(&list, &library);
    assert!(html.contains("@page { size: A4; margin: 0 }"), "{html}");
    assert!(html.contains("'Berkeley Mono'"), "{html}");
    assert!(html.contains("<h1>Weekend &lt;Hut&gt;</h1>"), "{html}");
    assert!(html.contains("Two nights in May"), "{html}");
    assert!(
        html.contains("1640 g total · 480 g base · 700 g worn · 460 g consumable"),
        "{html}"
    );
    assert_eq!(html.matches("<td class=\"box\">☐</td>").count(), 3);
    assert!(
        html.contains("<span>Shelter</span><span>1180 g</span>"),
        "{html}"
    );
    assert!(
        html.contains("Invented Tarp <span class=\"dim\">silnylon, 3 x 3 m</span>"),
        "{html}"
    );
    assert!(html.contains("<td class=\"mark\">worn</td>"), "{html}");
    assert!(html.contains("<td class=\"qty\">2×</td>"), "{html}");
    assert!(
        html.contains("<td class=\"mark\">cons</td><td class=\"grams\">460 g</td>"),
        "{html}"
    );
    assert_eq!(html.matches("<section class=\"page\">").count(), 1);
}

#[test]
fn a_long_list_goes_on_to_the_back_and_never_to_a_third_page() {
    let (mut list, library) = weekend();
    let rows: Vec<Row> = (0..150)
        .map(|index| row(10 + index, 1, 1, Flags::default()))
        .collect();
    list.categories = (0..3)
        .map(|index| category(10 + index, &format!("Box {index}"), rows.clone()))
        .collect();
    let html = html(&list, &library);
    assert_eq!(html.matches("<section class=\"page\">").count(), 2);
    let (front, back) = html.split_once("</section>").unwrap();
    assert!(
        front.contains("Box 0") && !front.contains("Box 2"),
        "{front}"
    );
    assert!(back.contains("Box 2"), "{back}");
    assert!(back.contains("… 73 more rows"), "{back}");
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

#[test]
fn a_category_that_does_not_fit_its_column_starts_the_next_one() {
    let (list, library) = boxes(4, 50);
    let html = html(&list, &library);
    let (front, back) = html.split_once("</section>").unwrap();
    for index in 0..3 {
        assert!(front.contains(&format!("Box {index}")), "{front}");
    }
    assert!(back.contains("Box 3"), "{back}");
    assert!(!html.contains("more rows"), "{html}");
}

#[test]
fn a_list_too_long_for_two_pages_counts_the_rows_that_are_left() {
    let (list, library) = boxes(10, 70);
    let html = html(&list, &library);
    assert_eq!(html.matches("<section class=\"page\">").count(), 2);
    // The head takes 12 lines of each front column, so five categories fit and five stay out.
    assert!(html.contains("… 350 more rows"), "{html}");
}
