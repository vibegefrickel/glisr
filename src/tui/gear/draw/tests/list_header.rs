//! The header of one list: the rows beside the icon, the flags row, the kind glyph, the short
//! header of a small pane and the rule above the first heading.

use ratatui::style::{Color, Modifier};

use super::*;
use crate::{
    model::{Flags, ListKind},
    tui::gear::format::{CONSUMABLE, PARTNER, REVIEW, WORN},
};

#[test]
fn the_header_has_four_rows_beside_the_icon_and_the_rows_come_below_the_rule() {
    let mut app = ridge();
    let terminal = drawn(&mut app, 120, 26);
    let (x, top) = content_origin(&app);
    let title = content_row(&terminal, &app, top);
    assert_eq!(
        title.trim(),
        "Bavarian Forest ★",
        "the header has no kind name"
    );
    let (name_x, _) = find(&terminal, "Bavarian Forest ★");
    assert!(
        cell(&terminal, name_x, top)
            .modifier
            .contains(Modifier::BOLD)
    );
    let totals = row_of(&terminal, top + 1);
    assert!(
        totals.contains("pack 2466 g · base 466 g · worn 220 g · consumable 2000 g · total 2686 g"),
        "{}",
        shown(&terminal)
    );
    let (total_x, _) = find(&terminal, "total 2686 g");
    assert!(
        cell(&terminal, total_x, top + 1)
            .modifier
            .contains(Modifier::BOLD)
    );
    assert!(
        row_of(&terminal, top + 2).contains("3 categories · 8 rows · 8 items"),
        "{}",
        shown(&terminal)
    );
    let flags = row_of(&terminal, top + 3);
    assert!(
        flags.contains(&format!(
            "{WORN} 1 worn · {CONSUMABLE} 1 consumable · {PARTNER} 1 partner"
        )),
        "{flags}"
    );
    assert!(
        !flags.contains('…'),
        "a narrow row drops whole parts: {flags}"
    );
    // The glyph of the kind sits on the second row of the header, in the colour of the kind.
    let icon = cell(&terminal, x + 1, top + 1);
    assert_eq!(icon.symbol(), "\u{f0e10}", "{}", shown(&terminal));
    assert_eq!(icon.fg, Color::Blue);
    assert_eq!(cell(&terminal, x + 2, top + 1).symbol(), " ");
    let line = row_of(&terminal, top + 4);
    assert!(line.contains("├────") && line.contains("─┤"), "{line}");
    assert!(
        row_of(&terminal, top + 5).contains("Shelter"),
        "{}",
        shown(&terminal)
    );
    let text = screen(&terminal);
    assert!(
        !text.contains("Three days on the ridge.") && !text.contains('█'),
        "the details show the note and the chart{}",
        shown(&terminal)
    );
}

#[test]
fn the_flags_row_counts_only_the_flags_in_use_and_a_list_without_flags_has_none() {
    let mut app = ridge();
    for category in &mut app.library.lists[0].categories {
        for row in &mut category.rows {
            row.flags = Flags {
                review: row.qty == 1,
                ..Flags::default()
            };
        }
    }
    let terminal = drawn(&mut app, 120, 26);
    let (_, top) = content_origin(&app);
    let flags = content_row(&terminal, &app, top + 3);
    assert_eq!(
        flags.trim(),
        format!("{REVIEW} 6 review"),
        "{}",
        shown(&terminal)
    );
    for category in &mut app.library.lists[0].categories {
        for row in &mut category.rows {
            row.flags = Flags::default();
        }
    }
    let terminal = drawn(&mut app, 120, 26);
    assert!(
        content_row(&terminal, &app, top + 3).trim().is_empty(),
        "{}",
        shown(&terminal)
    );
    assert!(
        row_of(&terminal, top + 4).contains("├────"),
        "the header keeps its 4 rows{}",
        shown(&terminal)
    );
}

#[test]
fn a_kind_changes_the_glyph_and_the_colour_in_the_header() {
    let mut app = ridge();
    app.library.lists[0].kind = ListKind::Winter;
    let terminal = drawn(&mut app, 120, 26);
    let (x, top) = content_origin(&app);
    let icon = cell(&terminal, x + 1, top + 1);
    assert_eq!(icon.symbol(), "\u{f0717}", "{}", shown(&terminal));
    assert_eq!(icon.fg, Color::Cyan);
}

#[test]
fn a_small_pane_gets_the_short_header_with_the_name_and_the_total() {
    let mut app = ridge();
    let terminal = drawn(&mut app, 80, 12);
    let (x, top) = content_origin(&app);
    let short = content_row(&terminal, &app, top);
    assert!(
        short.contains("Bavarian Forest ★ · total 2686 g"),
        "{}",
        shown(&terminal)
    );
    assert_eq!(cell(&terminal, x + 1, top).symbol(), "B");
    assert!(
        row_of(&terminal, top + 1).contains("├────"),
        "{}",
        shown(&terminal)
    );
    assert!(
        !content_row(&terminal, &app, top).contains('\u{f0e10}'),
        "the short header has no icon"
    );
}

#[test]
fn the_first_heading_comes_directly_below_the_rule_of_the_header() {
    let mut app = content_app(Selection::List(ListId(2)));
    let terminal = drawn(&mut app, 120, 26);
    let (_, top) = content_origin(&app);
    assert!(
        row_of(&terminal, top + 1).contains("pack 950 g"),
        "{}",
        shown(&terminal)
    );
    assert!(
        row_of(&terminal, top + 4).contains("├────"),
        "{}",
        shown(&terminal)
    );
    assert!(
        row_of(&terminal, top + 5).contains("Sleep"),
        "{}",
        shown(&terminal)
    );
}

#[test]
fn a_narrow_header_drops_the_unit_then_keeps_the_base_and_the_total() {
    let mut app = ridge();
    let terminal = drawn(&mut app, 110, 26);
    let (_, top) = content_origin(&app);
    let totals = row_of(&terminal, top + 1);
    assert!(
        totals.contains("pack 2466 · base 466 · worn 220 · consumable 2000 · total 2686"),
        "{}",
        shown(&terminal)
    );
    let terminal = drawn(&mut app, 80, 26);
    let totals = content_row(&terminal, &app, top + 1);
    assert!(
        totals.contains("base 466 g · total 2686 g") && !totals.contains("pack"),
        "{}",
        shown(&terminal)
    );
    let terminal = drawn(&mut app, 60, 26);
    let totals = content_row(&terminal, &app, top + 1);
    assert!(
        totals.contains("total 2686 g") && !totals.contains("base"),
        "{}",
        shown(&terminal)
    );
}

#[test]
fn the_counts_row_shows_the_packed_rows_of_the_rows_with_a_qty() {
    let mut app = ridge();
    let terminal = drawn(&mut app, 120, 26);
    let (_, top) = content_origin(&app);
    assert!(!row_of(&terminal, top + 2).contains("packed"));
    // The pot has `qty` 0, so it counts in neither number.
    for category in &mut app.library.lists[0].categories {
        for row in &mut category.rows {
            row.flags.packed = row.qty == 0 || row.flags.consumable || row.flags.partner;
        }
    }
    let terminal = drawn(&mut app, 120, 26);
    assert!(
        row_of(&terminal, top + 2).contains("3 categories · 8 rows · 8 items · packed 2/7"),
        "{}",
        shown(&terminal)
    );
}
