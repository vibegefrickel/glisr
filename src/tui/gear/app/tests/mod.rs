//! App tests: the shared helpers. Each topic has its own file. The draw, mouse and session tests
//! use the helpers too. The gear is invented.

use super::*;
use crate::model::{
    Category, CategoryId, ClosetCategory, ClosetCategoryId, Flags, Grams, Item, ItemId, List,
    ListKind, Row, RowId,
};

mod content;
mod editor;
pub(crate) mod edits;
mod filter;
mod navigation;
mod note;

/// The closet: 8 items in 3 closet categories, as (id, name, description, grams, category).
const ITEMS: [(i64, &str, &str, u32, i64); 8] = [
    (1, "Tarp", "DCF 2.5 x 3 m, guylines", 312, 1),
    (2, "Stakes", "Ti shepherd hooks", 66, 1),
    (3, "Quilt", "800 fill, comfort 0 C", 610, 1),
    (4, "Stove", "Ti alcohol burner", 28, 2),
    (5, "Pot", "750 ml", 104, 2),
    (6, "Water", "One liter", 1000, 2),
    (7, "Rain jacket", "", 220, 3),
    (8, "Wool socks", "Merino, spare pair", 60, 3),
];

/// The flags `worn`.
pub(crate) const WORN: Flags = Flags {
    worn: true,
    consumable: false,
    partner: false,
    undecided: false,
    reweigh: false,
    luxury: false,
    review: false,
    packed: false,
};

pub(crate) fn library() -> Library {
    Library {
        closet_categories: ["Shelter", "Kitchen", "Clothing"]
            .into_iter()
            .zip(1..)
            .map(|(name, id)| ClosetCategory {
                id: ClosetCategoryId(id),
                name: name.to_owned(),
                position: u32::try_from(id).unwrap() - 1,
            })
            .collect(),
        items: ITEMS
            .iter()
            .map(|&(id, name, description, grams, category)| Item {
                id: ItemId(id),
                name: name.to_owned(),
                description: description.to_owned(),
                weight: Grams::new(grams),
                closet_category: ClosetCategoryId(category),
            })
            .collect(),
        lists: vec![ridge(), winter(), elbe()],
    }
}

/// A row of `item` with `qty` and `flags`. The row id is the item id plus 100 times the
/// category id, so each row id is unique.
pub(crate) fn row(category: i64, item: i64, qty: u32, flags: Flags) -> Row {
    Row {
        id: RowId(category * 100 + item),
        item: ItemId(item),
        position: 0,
        qty,
        flags,
    }
}

pub(crate) fn category(id: i64, name: &str, rows: Vec<Row>) -> Category {
    Category {
        id: CategoryId(id),
        name: name.to_owned(),
        position: 0,
        rows,
    }
}

pub(crate) fn list(id: i64, name: &str, starred: bool, categories: Vec<Category>) -> List {
    List {
        id: ListId(id),
        name: name.to_owned(),
        description: String::new(),
        starred,
        template: false,
        kind: ListKind::Gear,
        links: Vec::new(),
        position: 0,
        categories,
    }
}

/// The starred list with every flag: 8 rows, total 2686 g, base 466 g, worn 220 g and
/// consumable 2000 g. The quilt is `partner` and the pot has `qty` 0.
fn ridge() -> List {
    let partner = Flags {
        partner: true,
        ..Flags::default()
    };
    let consumable = Flags {
        consumable: true,
        ..Flags::default()
    };
    let marks = Flags {
        undecided: true,
        reweigh: true,
        luxury: true,
        review: true,
        ..Flags::default()
    };
    List {
        description: "Three days on the ridge.".to_owned(),
        ..list(
            1,
            "Bavarian Forest",
            true,
            vec![
                category(
                    11,
                    "Shelter",
                    vec![
                        row(11, 1, 1, Flags::default()),
                        row(11, 2, 1, Flags::default()),
                        row(11, 3, 1, partner),
                    ],
                ),
                category(
                    12,
                    "Kitchen",
                    vec![
                        row(12, 4, 1, Flags::default()),
                        row(12, 6, 2, consumable),
                        row(12, 5, 0, Flags::default()),
                    ],
                ),
                category(
                    13,
                    "Clothing",
                    vec![row(13, 7, 1, WORN), row(13, 8, 1, marks)],
                ),
            ],
        )
    }
}

/// The list without a star, between the two starred lists in the order of the store.
fn winter() -> List {
    List {
        description: "Snow camp".to_owned(),
        ..list(
            3,
            "Winter overnighter",
            false,
            vec![category(
                31,
                "Gear",
                vec![row(31, 3, 1, Flags::default()), row(31, 7, 1, WORN)],
            )],
        )
    }
}

/// The second starred list.
fn elbe() -> List {
    list(
        2,
        "Elbe by bike",
        true,
        vec![
            category(
                21,
                "Sleep",
                vec![
                    row(21, 3, 1, Flags::default()),
                    row(21, 1, 1, Flags::default()),
                ],
            ),
            category(22, "Cook", vec![row(22, 4, 1, Flags::default())]),
        ],
    )
}

/// The app of most tests: the library above in the maximal layout.
pub(crate) fn app() -> App {
    App::new(library(), Layout::Maximal)
}

/// The app with no starred list.
pub(crate) fn app_without_stars() -> App {
    let mut library = library();
    for list in &mut library.lists {
        list.starred = false;
    }
    App::new(library, Layout::Maximal)
}

/// The app with `entry` selected in the left pane.
pub(crate) fn app_on(selection: Selection) -> App {
    let mut app = app();
    app.select(selection);
    app
}

/// Types `text` into the filter of the pane with the focus and keeps it with Enter.
pub(crate) fn type_filter(app: &mut App, text: &str) {
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    app.apply(Action::Filter);
    for character in text.chars() {
        app.filter_key(KeyEvent::new(KeyCode::Char(character), KeyModifiers::NONE));
    }
    app.filter_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
}

#[test]
fn the_fixture_has_the_totals_of_its_comment() {
    let library = library();
    let totals = crate::model::Totals::of_list(&library.lists[0], &library);
    assert_eq!(totals.rows, 8);
    assert_eq!(totals.total, Grams::new(2686));
    assert_eq!(totals.base, Grams::new(466));
    assert_eq!(totals.worn, Grams::new(220));
    assert_eq!(totals.consumable, Grams::new(2000));
}
