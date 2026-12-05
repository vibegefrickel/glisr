//! The categories of one list with their rows: the heading colours and counts, the flag glyphs,
//! the dim rows, the narrow pane and the order of `zo`. The details tests hold the chart and the
//! note.

use ratatui::style::{Color, Modifier};

use super::*;
use crate::tui::gear::{
    colors::category_color,
    format::{CONSUMABLE, LUXURY, PACKED, PARTNER, REWEIGH, UNDECIDED, WORN},
};

/// The first cell of the flag column: 8 slots of 2 cells left of the weight column, which is as
/// wide as `2000 g`, inside the padding of the right pane.
fn flags_x(app: &App) -> u16 {
    app.mouse.layout.content.right() - 1 - 6 - 16
}

#[test]
fn each_category_takes_its_colour_in_the_heading() {
    let mut app = ridge();
    let terminal = drawn(&mut app, 80, 40);
    let (_, top) = content_origin(&app);
    let colors: Vec<Color> = (0..3).map(category_color).collect();
    for (index, name) in ["Shelter", "Kitchen", "Clothing"].into_iter().enumerate() {
        let y = (top + 5..40)
            .find(|&y| row_of(&terminal, y).contains(name))
            .unwrap_or_else(|| panic!("no heading {name}{}", shown(&terminal)));
        let content = app.mouse.layout.content;
        let block: Vec<Cell> = (content.x + 1..content.right() - 1)
            .map(|x| cell(&terminal, x, y))
            .collect();
        if index == 0 {
            // The cursor stands on the first heading, so it shows the selection.
            assert!(
                block.iter().all(|cell| cell.bg == frame::accent()),
                "{name}"
            );
            continue;
        }
        assert!(
            block
                .iter()
                .all(|cell| cell.bg == colors[index] && cell.fg == Color::Black),
            "the heading {name} is a block in its colour{}",
            shown(&terminal)
        );
        assert!(
            block
                .iter()
                .any(|cell| cell.modifier.contains(Modifier::BOLD))
        );
    }
}

#[test]
fn an_empty_line_comes_before_each_heading_but_the_first() {
    let mut app = ridge();
    let terminal = drawn(&mut app, 80, 40);
    let (_, top) = content_origin(&app);
    assert!(
        row_of(&terminal, top + 5).contains("Shelter"),
        "{}",
        shown(&terminal)
    );
    for name in ["Kitchen", "Clothing"] {
        let y = (top + 6..40)
            .find(|&y| row_of(&terminal, y).contains(&format!("{name} ")))
            .unwrap_or_else(|| panic!("no heading {name}{}", shown(&terminal)));
        assert!(
            content_row(&terminal, &app, y - 1).trim().is_empty(),
            "an empty line before {name}{}",
            shown(&terminal)
        );
    }
}

#[test]
fn a_heading_shows_the_row_count_and_the_subtotal() {
    let mut app = ridge();
    let terminal = drawn(&mut app, 80, 26);
    let (_, top) = content_origin(&app);
    let shelter = row_of(&terminal, top + 5);
    assert!(
        shelter.contains("Shelter") && shelter.contains("3 rows  378 g"),
        "{shelter}"
    );
    let (_, y) = find(&terminal, "Stove");
    assert!(
        row_of(&terminal, y - 1).contains("3 rows  2028 g"),
        "{}",
        shown(&terminal)
    );
}

#[test]
fn a_row_shows_the_qty_the_name_the_description_the_flags_and_the_weight() {
    let mut app = ridge();
    let terminal = drawn(&mut app, 120, 30);
    let x = flags_x(&app);
    let slots = |name: &str| {
        let (_, y) = find(&terminal, name);
        (0..6)
            .map(|slot| cell(&terminal, x + slot * 2, y).symbol().to_owned())
            .collect::<Vec<_>>()
    };
    let glyph = |character: char| character.to_string();
    assert_eq!(slots("Tarp"), vec![" ".to_owned(); 6]);
    assert_eq!(slots("Rain jacket")[0], glyph(WORN));
    assert_eq!(slots("Water")[1], glyph(CONSUMABLE));
    assert_eq!(slots("Quilt")[2], glyph(PARTNER));
    assert_eq!(
        slots("Wool socks")[3..],
        [glyph(UNDECIDED), glyph(REWEIGH), glyph(LUXURY)]
    );
    let (_, y) = find(&terminal, "Water");
    let line = row_of(&terminal, y);
    assert!(line.contains("│ 2  Water "), "the qty comes first: {line}");
    assert!(line.contains("One liter"), "{line}");
    assert!(
        line.trim_end().ends_with("2000 g │"),
        "the weight × qty at the edge: {line}"
    );
}

#[test]
fn a_row_with_qty_zero_or_partner_is_dim() {
    let mut app = ridge();
    let terminal = drawn(&mut app, 80, 26);
    for name in ["Pot", "Quilt"] {
        let (x, y) = find(&terminal, name);
        assert_eq!(cell(&terminal, x, y).fg, frame::dim_color(), "{name}");
    }
    let (x, y) = find(&terminal, "Stove");
    assert_ne!(cell(&terminal, x, y).fg, frame::dim_color());
}

#[test]
fn a_narrow_pane_cuts_the_description_and_keeps_the_flags_and_the_weight() {
    let mut app = ridge();
    app.panes = frame::Panes::new(FrameLayout::Minimal, true);
    let terminal = drawn(&mut app, 68, 30);
    let (_, y) = find(&terminal, "Rain");
    let line = row_of(&terminal, y);
    assert_eq!(
        cell(&terminal, flags_x(&app), y).symbol(),
        WORN.to_string(),
        "{line}"
    );
    assert!(line.trim_end().ends_with("220 g"), "{line}");
    let (_, y) = find(&terminal, "Tarp");
    let line = row_of(&terminal, y);
    assert!(!line.contains("guylines"), "{line}");
    assert!(line.trim_end().ends_with("312 g"), "{line}");
}

#[test]
fn a_tiny_pane_draws_what_fits() {
    let mut app = ridge();
    let terminal = drawn(&mut app, 80, 5);
    assert!(
        screen(&terminal).contains("Bavarian Forest"),
        "{}",
        shown(&terminal)
    );
    assert!(app.mouse.layout.lines.is_empty());
}

#[test]
fn a_list_that_is_gone_draws_an_empty_pane() {
    let mut app = ridge();
    app.library.lists.retain(|list| list.id != ListId(1));
    let terminal = drawn(&mut app, 80, 26);
    assert!(app.mouse.layout.lines.is_empty());
    assert!(!screen(&terminal).contains("total 2686 g"));
}

#[test]
fn z_o_sorts_the_rows_and_shows_the_order_in_the_bar() {
    let mut app = ridge();
    let order = |terminal: &Terminal<TestBackend>, names: [&str; 3]| {
        let rows: Vec<u16> = names.iter().map(|name| find(terminal, name).1).collect();
        assert!(
            rows.is_sorted(),
            "{names:?} in this order{}",
            shown(terminal)
        );
    };
    let terminal = drawn(&mut app, 140, 40);
    order(&terminal, ["Tarp", "Stakes", "Quilt"]);
    assert!(
        !row_of(&terminal, 38).contains("sort"),
        "{}",
        shown(&terminal)
    );
    app.apply(Action::NextOrder);
    let terminal = drawn(&mut app, 140, 40);
    order(&terminal, ["Quilt", "Tarp", "Stakes"]);
    order(&terminal, ["Water", "Stove", "Pot"]);
    let bar = row_of(&terminal, 38);
    assert!(
        bar.contains("sort weight") && !bar.contains("chart"),
        "the measure of the chart shows in the details only: {bar}"
    );
    app.apply(Action::NextOrder);
    let terminal = drawn(&mut app, 140, 40);
    order(&terminal, ["Quilt", "Stakes", "Tarp"]);
    order(&terminal, ["Pot", "Stove", "Water"]);
    assert!(
        row_of(&terminal, 38).contains("sort name"),
        "{}",
        shown(&terminal)
    );
    app.apply(Action::NextOrder);
    let terminal = drawn(&mut app, 140, 40);
    order(&terminal, ["Tarp", "Stakes", "Quilt"]);
    assert!(
        !row_of(&terminal, 38).contains("sort"),
        "{}",
        shown(&terminal)
    );
}

#[test]
fn a_packed_row_has_the_check_in_the_last_slot_and_a_dim_name() {
    let mut app = ridge();
    app.library.lists[0].categories[0].rows[0].flags.packed = true;
    let terminal = drawn(&mut app, 80, 26);
    let check = flags_x(&app) + 14;
    let (x, y) = find(&terminal, "Tarp");
    assert_eq!(cell(&terminal, check, y).symbol(), PACKED.to_string());
    assert_eq!(
        cell(&terminal, check + 1, y).symbol(),
        " ",
        "the glyph keeps its slot"
    );
    assert_eq!(cell(&terminal, x, y).fg, frame::dim_color());
    let line = row_of(&terminal, y);
    let (weight, _) = find(&terminal, "312 g");
    assert_ne!(cell(&terminal, weight, y).fg, frame::dim_color(), "{line}");
    let (x, y) = find(&terminal, "Stakes");
    assert_eq!(cell(&terminal, check, y).symbol(), " ");
    assert_ne!(cell(&terminal, x, y).fg, frame::dim_color());
}
