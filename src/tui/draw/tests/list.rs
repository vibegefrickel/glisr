//! The view of one list: the header, the chart, the rule, the categories with their rows, the
//! flag glyphs, the dim rows and the narrow pane.

use ratatui::style::{Color, Modifier};
use tuilibr::cells;

use super::*;
use crate::{
    model::{Flags, ListId, ListKind, Measure},
    tui::{
        app::tests::{category, library, list, row},
        format::{CONSUMABLE, LUXURY, PARTNER, REVIEW, REWEIGH, UNDECIDED, WORN},
    },
};

fn ridge() -> App {
    content_app(Selection::List(ListId(1)))
}

/// The top left cell of the right pane, outside the padding.
fn content_origin(app: &App) -> (u16, u16) {
    let content = app.mouse.layout.content;
    (content.x, content.y)
}

/// The colour of the first bar cell on row `y`.
fn bar_color(terminal: &Terminal<TestBackend>, y: u16) -> Color {
    let width = terminal.backend().buffer().area.width;
    (0..width)
        .map(|x| cell(terminal, x, y))
        .find(|cell| !cell.symbol().is_empty() && "█▏▎▍▌▋▊▉".contains(cell.symbol()))
        .map_or_else(
            || panic!("no bar on row {y}{}", shown(terminal)),
            |cell| cell.fg,
        )
}

#[test]
fn the_header_has_four_rows_beside_the_icon_and_the_note_comes_below_the_chart() {
    let mut app = ridge();
    let terminal = drawn(&mut app, 120, 26);
    let (x, top) = content_origin(&app);
    let title = content_row(&terminal, &app, top + 1);
    assert!(title.contains("Bavarian Forest ★"), "{}", shown(&terminal));
    assert!(title.trim_end().ends_with("gear"), "{title}");
    let (name_x, _) = find(&terminal, "Bavarian Forest ★");
    assert!(
        cell(&terminal, name_x, top + 1)
            .modifier
            .contains(Modifier::BOLD)
    );
    let (kind_x, _) = find(&terminal, "gear");
    assert_eq!(cell(&terminal, kind_x, top + 1).fg, frame::dim_color());
    let totals = row_of(&terminal, top + 2);
    assert!(
        totals.contains("pack 2466 g · base 466 g · worn 220 g · consumable 2000 g · total 2686 g"),
        "{}",
        shown(&terminal)
    );
    let (total_x, _) = find(&terminal, "total 2686 g");
    assert!(
        cell(&terminal, total_x, top + 2)
            .modifier
            .contains(Modifier::BOLD)
    );
    assert!(
        row_of(&terminal, top + 3).contains("3 categories · 8 rows · 8 items"),
        "{}",
        shown(&terminal)
    );
    let flags = row_of(&terminal, top + 4);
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
    // The glyph of the kind sits in the middle row of the picture box, in the colour of the kind.
    let icon = cell(&terminal, x + 3, top + 2);
    assert_eq!(icon.symbol(), "\u{f0e10}", "{}", shown(&terminal));
    assert_eq!(icon.fg, Color::Blue);
    assert_eq!(cell(&terminal, x + 4, top + 2).symbol(), " ");
    for y in [top + 5, top + 9] {
        let line = row_of(&terminal, y);
        assert!(line.contains("├────") && line.contains("─┤"), "{line}");
    }
    let (note_x, note_y) = find(&terminal, "Three days on the ridge.");
    assert_eq!((note_x, note_y), (x + 1, top + 10));
    assert_eq!(
        cell(&terminal, note_x, note_y).fg,
        frame::note().fg.unwrap_or_default()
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
    let flags = content_row(&terminal, &app, top + 4);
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
        content_row(&terminal, &app, top + 4).trim().is_empty(),
        "{}",
        shown(&terminal)
    );
    assert!(
        row_of(&terminal, top + 5).contains("├────"),
        "the header keeps its 4 rows{}",
        shown(&terminal)
    );
}

#[test]
fn a_kind_changes_the_glyph_the_colour_and_the_name_in_the_header() {
    let mut app = ridge();
    app.library.lists[0].kind = ListKind::Winter;
    let terminal = drawn(&mut app, 120, 26);
    let (x, top) = content_origin(&app);
    let icon = cell(&terminal, x + 3, top + 2);
    assert_eq!(icon.symbol(), "\u{f0717}", "{}", shown(&terminal));
    assert_eq!(icon.fg, Color::Cyan);
    assert!(
        content_row(&terminal, &app, top + 1)
            .trim_end()
            .ends_with("winter")
    );
}

#[test]
fn a_small_pane_gets_the_short_header_with_the_name_and_the_total() {
    let mut app = ridge();
    let terminal = drawn(&mut app, 80, 12);
    let (x, top) = content_origin(&app);
    let short = content_row(&terminal, &app, top + 1);
    assert!(
        short.contains("Bavarian Forest ★ · total 2686 g"),
        "{}",
        shown(&terminal)
    );
    assert!(short.trim_end().ends_with("gear"), "{short}");
    assert_eq!(cell(&terminal, x + 1, top + 1).symbol(), "B");
    assert!(
        row_of(&terminal, top + 2).contains("├────"),
        "{}",
        shown(&terminal)
    );
    assert!(
        !content_row(&terminal, &app, top + 1).contains('\u{f0e10}'),
        "the short header has no icon"
    );
}

#[test]
fn a_long_note_wraps_and_keeps_its_line_breaks_and_is_never_cut() {
    let mut app = ridge();
    app.library.lists[0].description = "Three days on the ridge with two huts and one bivouac. \
        The second day climbs to the col above the lake.\nWater at the second hut only."
        .to_owned();
    let terminal = drawn(&mut app, 120, 30);
    let (_, top) = content_origin(&app);
    assert!(
        row_of(&terminal, top + 2).contains("pack 2466 g"),
        "{}",
        shown(&terminal)
    );
    let rows: Vec<String> = (top + 10..top + 14).map(|y| row_of(&terminal, y)).collect();
    assert!(rows[0].contains("│ Three days on the ridge "), "{rows:?}");
    assert!(rows[1].contains("the lake. "), "{rows:?}");
    assert!(
        rows[2].contains("│ Water at the second hut only. "),
        "{rows:?}"
    );
    assert!(
        content_row(&terminal, &app, top + 13).trim().is_empty(),
        "{rows:?}"
    );
    assert!(!screen(&terminal).contains('…'), "{}", shown(&terminal));
}

#[test]
fn a_list_without_a_note_shows_the_totals_row_and_no_note_lines() {
    let mut app = content_app(Selection::List(ListId(2)));
    let terminal = drawn(&mut app, 120, 26);
    let (_, top) = content_origin(&app);
    assert!(
        row_of(&terminal, top + 2).contains("pack 950 g"),
        "{}",
        shown(&terminal)
    );
    assert!(
        row_of(&terminal, top + 5).contains("├────"),
        "{}",
        shown(&terminal)
    );
    assert!(
        row_of(&terminal, top + 8).contains("├────"),
        "{}",
        shown(&terminal)
    );
    assert!(
        row_of(&terminal, top + 9).contains("Sleep"),
        "the first heading comes directly below the chart{}",
        shown(&terminal)
    );
}

#[test]
fn a_long_note_scrolls_away_with_the_rows_and_the_header_and_the_chart_stay() {
    let mut app = ridge();
    app.library.lists[0].description = (1..=6)
        .map(|day| format!("Day {day}"))
        .collect::<Vec<_>>()
        .join("\n");
    let terminal = drawn(&mut app, 80, 26);
    let (_, top) = content_origin(&app);
    assert!(
        row_of(&terminal, top + 10).contains("Day 1"),
        "{}",
        shown(&terminal)
    );
    assert!(
        row_of(&terminal, top + 15).contains("Day 6"),
        "{}",
        shown(&terminal)
    );
    app.pane = Pane::Content;
    app.apply(Action::Last);
    let terminal = drawn(&mut app, 80, 26);
    assert!(!screen(&terminal).contains("Day "), "{}", shown(&terminal));
    assert!(
        row_of(&terminal, top + 2).contains("total 2686 g"),
        "{}",
        shown(&terminal)
    );
    assert!(
        row_of(&terminal, top + 6).contains("Shelter"),
        "{}",
        shown(&terminal)
    );
    assert!(
        screen(&terminal).contains("Wool socks"),
        "{}",
        shown(&terminal)
    );
    app.apply(Action::First);
    let terminal = drawn(&mut app, 80, 26);
    assert!(
        row_of(&terminal, top + 10).contains("Day 1"),
        "{}",
        shown(&terminal)
    );
}

#[test]
fn a_narrow_header_drops_the_unit_then_keeps_the_base_and_the_total() {
    let mut app = ridge();
    let terminal = drawn(&mut app, 110, 26);
    let (_, top) = content_origin(&app);
    let totals = row_of(&terminal, top + 2);
    assert!(
        totals.contains("pack 2466 · base 466 · worn 220 · consumable 2000 · total 2686"),
        "{}",
        shown(&terminal)
    );
    let terminal = drawn(&mut app, 80, 26);
    let totals = content_row(&terminal, &app, top + 2);
    assert!(
        totals.contains("base 466 g · total 2686 g") && !totals.contains("pack"),
        "{}",
        shown(&terminal)
    );
    let terminal = drawn(&mut app, 60, 26);
    let totals = content_row(&terminal, &app, top + 2);
    assert!(
        totals.contains("total 2686 g") && !totals.contains("base"),
        "{}",
        shown(&terminal)
    );
}

#[test]
fn the_chart_has_one_bar_per_category_and_the_longest_fills_the_width() {
    let mut app = ridge();
    let terminal = drawn(&mut app, 80, 26);
    let (_, top) = content_origin(&app);
    let shelter = row_of(&terminal, top + 6);
    let kitchen = row_of(&terminal, top + 7);
    let clothing = row_of(&terminal, top + 8);
    assert!(
        shelter.contains("Shelter") && shelter.contains("378 g"),
        "{shelter}"
    );
    assert!(
        kitchen.contains("Kitchen") && kitchen.contains("2028 g"),
        "{kitchen}"
    );
    assert!(
        clothing.contains("Clothing") && clothing.contains(" 280 g"),
        "{clothing}"
    );
    let full = |line: &str| line.chars().filter(|&character| character == '█').count();
    assert!(full(&kitchen) > 2 * full(&shelter), "{}", shown(&terminal));
    assert!(full(&shelter) > full(&clothing), "{}", shown(&terminal));
}

#[test]
fn each_category_takes_its_colour_in_the_heading_and_in_the_chart() {
    let mut app = ridge();
    let terminal = drawn(&mut app, 80, 40);
    let (_, top) = content_origin(&app);
    let colors = [Color::Blue, Color::Magenta, Color::Cyan];
    for (index, name) in ["Shelter", "Kitchen", "Clothing"].into_iter().enumerate() {
        assert_eq!(
            bar_color(&terminal, top + 6 + cells::to_u16(index)),
            colors[index]
        );
        let y = (top + 11..40)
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
fn the_category_of_the_cursor_is_bold_in_the_chart() {
    let mut app = ridge();
    let terminal = drawn(&mut app, 80, 26);
    let (x, top) = content_origin(&app);
    let name_cell = |terminal: &Terminal<TestBackend>, y: u16| cell(terminal, x + 1, y);
    assert!(
        name_cell(&terminal, top + 6)
            .modifier
            .contains(Modifier::BOLD)
    );
    assert_eq!(name_cell(&terminal, top + 6).fg, Color::Blue);
    assert!(
        !name_cell(&terminal, top + 7)
            .modifier
            .contains(Modifier::BOLD)
    );
    for _ in 0..5 {
        app.apply(Action::Down);
    }
    let terminal = drawn(&mut app, 80, 26);
    assert!(
        !name_cell(&terminal, top + 6)
            .modifier
            .contains(Modifier::BOLD)
    );
    assert!(
        name_cell(&terminal, top + 7)
            .modifier
            .contains(Modifier::BOLD)
    );
    assert_eq!(bar_color(&terminal, top + 7), Color::Magenta);
}

#[test]
fn an_empty_line_comes_before_each_heading_but_the_first() {
    let mut app = ridge();
    let terminal = drawn(&mut app, 80, 40);
    let (_, top) = content_origin(&app);
    assert!(
        row_of(&terminal, top + 10).contains("Three days on the ridge."),
        "the note comes first{}",
        shown(&terminal)
    );
    assert!(
        content_row(&terminal, &app, top + 11).trim().is_empty(),
        "an empty line after the note{}",
        shown(&terminal)
    );
    assert!(
        row_of(&terminal, top + 12).contains("Shelter"),
        "{}",
        shown(&terminal)
    );
    for name in ["Kitchen", "Clothing"] {
        let y = (top + 13..40)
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
fn t_shows_the_next_measure_in_the_chart() {
    let mut app = ridge();
    app.apply(Action::NextMeasure);
    app.apply(Action::NextMeasure);
    assert_eq!(app.measure, Measure::Worn);
    let terminal = drawn(&mut app, 80, 26);
    let (_, top) = content_origin(&app);
    let shelter = row_of(&terminal, top + 6);
    assert!(
        shelter.contains(" 0 g") && !shelter.contains('█'),
        "{shelter}"
    );
    assert!(row_of(&terminal, top + 8).contains("220 g"));
    assert!(
        row_of(&terminal, 24).contains("chart worn"),
        "{}",
        shown(&terminal)
    );
}

#[test]
fn a_heading_shows_the_row_count_and_the_subtotal() {
    let mut app = ridge();
    let terminal = drawn(&mut app, 80, 26);
    let (_, top) = content_origin(&app);
    let shelter = row_of(&terminal, top + 12);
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
fn a_row_shows_the_flags_the_qty_the_name_the_description_and_the_weight() {
    let mut app = ridge();
    let terminal = drawn(&mut app, 120, 30);
    let (x, _) = content_origin(&app);
    let slots = |name: &str| {
        let (_, y) = find(&terminal, name);
        (0..6)
            .map(|slot| cell(&terminal, x + 1 + slot * 2, y).symbol().to_owned())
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
    assert!(line.contains(" 2  Water "), "{line}");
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
    app.layout = FrameLayout::Minimal;
    let terminal = drawn(&mut app, 64, 30);
    let (x, _) = content_origin(&app);
    let (_, y) = find(&terminal, "Rain");
    let line = row_of(&terminal, y);
    assert_eq!(
        cell(&terminal, x + 1, y).symbol(),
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
fn a_short_pane_drops_the_chart_and_keeps_the_rows() {
    let mut app = ridge();
    let terminal = drawn(&mut app, 80, 12);
    let (_, top) = content_origin(&app);
    assert!(!screen(&terminal).contains('█'), "{}", shown(&terminal));
    assert!(
        row_of(&terminal, top + 3).contains("Three days on the ridge."),
        "{}",
        shown(&terminal)
    );
    assert!(
        row_of(&terminal, top + 5).contains("Shelter"),
        "{}",
        shown(&terminal)
    );
    assert_eq!(app.content_rows, 4);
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
fn the_chart_shows_at_most_twelve_categories() {
    let mut library = library();
    let categories = (0..15)
        .map(|index| {
            category(
                100 + index,
                &format!("Bag {index}"),
                vec![row(100 + index, 1, 1, Flags::default())],
            )
        })
        .collect();
    library.lists.push(list(9, "Many bags", false, categories));
    let mut app = App::new(library, FrameLayout::Maximal);
    app.select(Selection::List(ListId(9)));
    let terminal = drawn(&mut app, 80, 40);
    let bars = (0..40)
        .filter(|&y| row_of(&terminal, y).contains('█'))
        .count();
    assert_eq!(bars, 12, "{}", shown(&terminal));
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
fn o_sorts_the_rows_and_shows_the_order_in_the_bar() {
    let mut app = ridge();
    let order = |terminal: &Terminal<TestBackend>, names: [&str; 3]| {
        let rows: Vec<u16> = names.iter().map(|name| find(terminal, name).1).collect();
        assert!(
            rows.is_sorted(),
            "{names:?} in this order{}",
            shown(terminal)
        );
    };
    let terminal = drawn(&mut app, 80, 40);
    order(&terminal, ["Tarp", "Stakes", "Quilt"]);
    assert!(
        !row_of(&terminal, 38).contains("sort"),
        "{}",
        shown(&terminal)
    );
    app.apply(Action::NextOrder);
    let terminal = drawn(&mut app, 80, 40);
    order(&terminal, ["Quilt", "Tarp", "Stakes"]);
    order(&terminal, ["Water", "Stove", "Pot"]);
    let bar = row_of(&terminal, 38);
    assert!(
        bar.contains("chart total") && bar.contains("sort weight"),
        "{bar}"
    );
    app.apply(Action::NextOrder);
    let terminal = drawn(&mut app, 80, 40);
    order(&terminal, ["Quilt", "Stakes", "Tarp"]);
    order(&terminal, ["Pot", "Stove", "Water"]);
    assert!(
        row_of(&terminal, 38).contains("sort name"),
        "{}",
        shown(&terminal)
    );
    app.apply(Action::NextOrder);
    let terminal = drawn(&mut app, 80, 40);
    order(&terminal, ["Tarp", "Stakes", "Quilt"]);
    assert!(
        !row_of(&terminal, 38).contains("sort"),
        "{}",
        shown(&terminal)
    );
}

#[test]
fn a_note_taller_than_a_short_pane_shows_its_top_first_and_j_scrolls_to_its_end() {
    let mut app = ridge();
    app.library.lists[0].description = (1..=12)
        .map(|day| format!("Day {day}"))
        .collect::<Vec<_>>()
        .join("\n");
    app.pane = Pane::Content;
    let terminal = drawn(&mut app, 80, 20);
    assert!(screen(&terminal).contains("Day 1 "), "{}", shown(&terminal));
    assert!(
        !screen(&terminal).contains("3 rows  378 g"),
        "{}",
        shown(&terminal)
    );
    // The body has 5 rows: 9 scrolls bring the heading below the 12 note lines into view.
    for _ in 0..9 {
        app.apply(Action::Down);
        drawn(&mut app, 80, 20);
    }
    let terminal = drawn(&mut app, 80, 20);
    assert!(
        screen(&terminal).contains("Day 12 "),
        "{}",
        shown(&terminal)
    );
    assert!(
        screen(&terminal).contains("3 rows  378 g"),
        "{}",
        shown(&terminal)
    );
    assert!(
        !screen(&terminal).contains("Day 1 "),
        "{}",
        shown(&terminal)
    );
}
