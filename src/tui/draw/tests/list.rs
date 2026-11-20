//! The view of one list: the header, the chart, the rule, the categories with their rows, the
//! flag glyphs, the dim rows and the narrow pane.

use ratatui::style::Color;

use super::*;
use crate::{
    model::{Flags, ListId, Measure},
    tui::{
        app::tests::{category, library, list, row},
        format::{CONSUMABLE, LUXURY, PARTNER, REWEIGH, UNDECIDED, WORN},
    },
};

fn ridge() -> App {
    content_app(Selection::List(ListId(1)))
}

/// The top left cell of the right pane.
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
fn the_header_shows_the_name_the_description_and_the_totals() {
    let mut app = ridge();
    let terminal = drawn(&mut app, 120, 26);
    let (_, top) = content_origin(&app);
    let name = row_of(&terminal, top);
    assert!(name.contains("Bavarian Forest ★"), "{name}");
    assert!(name.contains("total 2686 g"), "{name}");
    assert!(row_of(&terminal, top + 1).contains("Three days on the ridge."));
    assert!(
        row_of(&terminal, top + 2)
            .contains("pack 2466 g · base 466 g · worn 220 g · consumable 2000 g"),
        "{}",
        shown(&terminal)
    );
    for y in [top + 3, top + 7] {
        let line = row_of(&terminal, y);
        assert!(line.contains("├────") && line.contains("─┤"), "{line}");
    }
}

#[test]
fn a_narrow_header_drops_the_unit_of_the_totals() {
    let mut app = ridge();
    let terminal = drawn(&mut app, 80, 26);
    let (_, top) = content_origin(&app);
    let totals = row_of(&terminal, top + 2);
    assert!(
        totals.contains("pack 2466 · base 466 · worn 220 · cons"),
        "{totals}"
    );
}

#[test]
fn the_chart_has_one_bar_per_category_and_the_longest_fills_the_width() {
    let mut app = ridge();
    let terminal = drawn(&mut app, 80, 26);
    let (_, top) = content_origin(&app);
    let shelter = row_of(&terminal, top + 4);
    let kitchen = row_of(&terminal, top + 5);
    let clothing = row_of(&terminal, top + 6);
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
fn the_bar_of_the_category_of_the_cursor_takes_the_accent() {
    let mut app = ridge();
    let terminal = drawn(&mut app, 80, 26);
    let (_, top) = content_origin(&app);
    assert_eq!(bar_color(&terminal, top + 4), frame::accent());
    assert_eq!(bar_color(&terminal, top + 5), frame::dim_color());
    for _ in 0..5 {
        app.apply(Action::Down);
    }
    let terminal = drawn(&mut app, 80, 26);
    assert_eq!(bar_color(&terminal, top + 4), frame::dim_color());
    assert_eq!(bar_color(&terminal, top + 5), frame::accent());
}

#[test]
fn t_shows_the_next_measure_in_the_chart() {
    let mut app = ridge();
    app.apply(Action::NextMeasure);
    app.apply(Action::NextMeasure);
    assert_eq!(app.measure, Measure::Worn);
    let terminal = drawn(&mut app, 80, 26);
    let (_, top) = content_origin(&app);
    let shelter = row_of(&terminal, top + 4);
    assert!(
        shelter.contains(" 0 g") && !shelter.contains('█'),
        "{shelter}"
    );
    assert!(row_of(&terminal, top + 6).contains("220 g"));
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
    let shelter = row_of(&terminal, top + 8);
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
    assert!(line.contains(" 2  Water "), "{line}");
    assert!(line.contains("One liter"), "{line}");
    assert!(
        line.trim_end().ends_with("2000 g│"),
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
    let terminal = drawn(&mut app, 60, 30);
    let (x, _) = content_origin(&app);
    let (_, y) = find(&terminal, "Rain");
    let line = row_of(&terminal, y);
    assert_eq!(cell(&terminal, x, y).symbol(), WORN.to_string(), "{line}");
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
        row_of(&terminal, top + 4).contains("Shelter"),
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
        screen(&terminal).contains("Bavarian Forest ★"),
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
