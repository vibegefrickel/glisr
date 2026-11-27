//! The details of a list: the header stays, the bar chart with the total, the note and the
//! links.

use ratatui::style::{Color, Modifier};
use tuilibr::cells;

use super::*;
use crate::{
    model::{Flags, Link, LinkId, Measure},
    tui::gear::{
        app::tests::{category, library, list, row},
        colors::category_color,
    },
};
/// `Bavarian Forest` in the details, with the focus in the right pane and the links of
/// `links`, as (label, URL).
fn details(links: &[(&str, &str)]) -> App {
    let mut app = content_app(Selection::List(ListId(1)));
    app.library.lists[0].links = links
        .iter()
        .zip(0..)
        .map(|((label, url), position)| Link {
            id: LinkId(i64::from(position) + 1),
            label: (*label).to_owned(),
            url: (*url).to_owned(),
            position,
        })
        .collect();
    app.list_view = ListView::Details;
    app.content_from_top();
    app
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
fn the_header_stays_and_the_chart_shows_each_category_in_its_colour() {
    let mut app = details(&[]);
    let terminal = drawn(&mut app, 120, 30);
    let (_, top) = content_origin(&app);
    assert_eq!(
        content_row(&terminal, &app, top).trim(),
        "Bavarian Forest ★",
        "{}",
        shown(&terminal)
    );
    assert!(row_of(&terminal, top + 4).contains("├────"));
    for index in 0..3 {
        assert_eq!(
            bar_color(&terminal, top + 5 + cells::to_u16(index)),
            category_color(index),
            "{}",
            shown(&terminal)
        );
    }
    assert!(row_of(&terminal, top + 9).contains("├────"));
}

#[test]
fn the_chart_has_one_bar_per_category_and_the_longest_fills_the_width() {
    let mut app = details(&[]);
    let terminal = drawn(&mut app, 80, 26);
    let (_, top) = content_origin(&app);
    let shelter = row_of(&terminal, top + 5);
    let kitchen = row_of(&terminal, top + 6);
    let clothing = row_of(&terminal, top + 7);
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
fn the_last_row_of_the_chart_shows_the_total_of_the_measure_in_bold() {
    let mut app = details(&[]);
    let terminal = drawn(&mut app, 80, 26);
    let (_, top) = content_origin(&app);
    let total = content_row(&terminal, &app, top + 8);
    assert!(
        total.trim_start().starts_with("TOTAL 2686 g") && !total.contains('█'),
        "the name of the measure sits just left of the total{}",
        shown(&terminal)
    );
    let (label_x, label_y) = find(&terminal, "TOTAL");
    assert_eq!(label_y, top + 8);
    assert!(
        cell(&terminal, label_x, label_y)
            .modifier
            .contains(Modifier::BOLD)
    );
    let width = |y: u16| content_row(&terminal, &app, y).trim_end().chars().count();
    assert_eq!(
        width(top + 8),
        width(top + 6),
        "the total aligns with the weights at the right{}",
        shown(&terminal)
    );
}

#[test]
fn t_shows_the_next_measure_in_the_chart() {
    let mut app = details(&[]);
    app.apply(Action::NextMeasure);
    app.apply(Action::NextMeasure);
    assert_eq!(app.measure, Measure::Worn);
    let terminal = drawn(&mut app, 80, 26);
    let (_, top) = content_origin(&app);
    let shelter = row_of(&terminal, top + 5);
    assert!(
        shelter.contains(" 0 g") && !shelter.contains('█'),
        "{shelter}"
    );
    assert!(row_of(&terminal, top + 7).contains("220 g"));
    let total = row_of(&terminal, top + 8);
    assert!(total.contains("WORN 220 g"), "{total}");
    // The tabs take room, so the right groups of the bar need a wider screen.
    let wide = drawn(&mut app, 140, 26);
    assert!(row_of(&wide, 24).contains("chart worn"), "{}", shown(&wide));
}

#[test]
fn the_chart_shows_at_most_twelve_categories_and_the_total_of_all() {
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
    app.list_view = ListView::Details;
    let terminal = drawn(&mut app, 80, 40);
    let bars = (0..40)
        .filter(|&y| row_of(&terminal, y).contains('█'))
        .count();
    assert_eq!(bars, 12, "{}", shown(&terminal));
    // 15 categories with the tarp of 312 g each.
    assert!(screen(&terminal).contains("4680 g"), "{}", shown(&terminal));
}

#[test]
fn the_note_and_the_links_come_below_the_rule_of_the_chart() {
    let mut app = details(&[
        ("Route", "https://example.org/route"),
        ("", "https://www.routeplanner.example/map"),
    ]);
    let terminal = drawn(&mut app, 120, 30);
    let (note_x, note_y) = find(&terminal, "Three days on the ridge.");
    assert!(
        row_of(&terminal, note_y - 1).contains("├────"),
        "{}",
        shown(&terminal)
    );
    assert_eq!(
        cell(&terminal, note_x, note_y).fg,
        frame::note().fg.unwrap_or_default()
    );
    let heading = row_of(&terminal, note_y + 2);
    assert!(
        heading.contains("Links") && heading.contains("2 links"),
        "{}",
        shown(&terminal)
    );
    // The label column is as wide as the widest label, `routeplanner.example`.
    assert!(
        row_of(&terminal, note_y + 3)
            .contains(&format!("{:<20}  https://example.org/route", "Route")),
        "{}",
        shown(&terminal)
    );
    let (url_x, url_y) = find(&terminal, "https://example.org/route");
    assert_eq!(cell(&terminal, url_x, url_y).fg, frame::dim_color());
    assert!(
        row_of(&terminal, note_y + 4)
            .contains("routeplanner.example  https://www.routeplanner.example/map"),
        "{}",
        shown(&terminal)
    );
}

#[test]
fn a_list_without_links_shows_the_hint_of_a() {
    let mut app = details(&[]);
    let terminal = drawn(&mut app, 120, 30);
    assert!(
        screen(&terminal).contains("a adds a link"),
        "{}",
        shown(&terminal)
    );
    assert!(
        row_of(&terminal, 29).contains("a add link"),
        "the hint names the keys of the details{}",
        shown(&terminal)
    );
    assert!(
        row_of(&terminal, 28).contains("chart total"),
        "{}",
        shown(&terminal)
    );
}

#[test]
fn a_short_pane_drops_the_chart_and_keeps_the_note_and_the_links() {
    let mut app = details(&[("Route", "https://example.org/route")]);
    let terminal = drawn(&mut app, 120, 14);
    let text = screen(&terminal);
    assert!(!text.contains('█'), "{}", shown(&terminal));
    assert!(text.contains("Three days on the ridge."), "{text}");
    assert!(text.contains("Links"), "{text}");
}

#[test]
fn a_long_note_wraps_and_keeps_its_line_breaks_and_is_never_cut() {
    let mut app = details(&[]);
    app.library.lists[0].description = "Three days on the ridge with two huts and one bivouac. \
        The second day climbs to the col above the lake.\nWater at the second hut only."
        .to_owned();
    let terminal = drawn(&mut app, 120, 30);
    let (_, top) = content_origin(&app);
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
fn a_note_taller_than_a_short_pane_scrolls_and_the_header_and_the_chart_stay() {
    let mut app = details(&[("Route", "https://example.org/route")]);
    app.library.lists[0].description = (1..=12)
        .map(|day| format!("Day {day}"))
        .collect::<Vec<_>>()
        .join("\n");
    app.content_from_top();
    let terminal = drawn(&mut app, 80, 26);
    let (_, top) = content_origin(&app);
    assert!(
        row_of(&terminal, top + 10).contains("Day 1 "),
        "{}",
        shown(&terminal)
    );
    assert!(
        !screen(&terminal).contains("1 link"),
        "{}",
        shown(&terminal)
    );
    app.apply(Action::Last);
    let terminal = drawn(&mut app, 80, 26);
    let text = screen(&terminal);
    assert!(
        text.contains("Day 12 ") && text.contains("1 link"),
        "{text}"
    );
    assert!(!text.contains("Day 1 "), "{text}");
    assert!(
        row_of(&terminal, top + 1).contains("total 2686 g"),
        "{text}"
    );
    assert!(row_of(&terminal, top + 5).contains("Shelter"), "{text}");
    app.apply(Action::First);
    let terminal = drawn(&mut app, 80, 26);
    assert!(
        row_of(&terminal, top + 10).contains("Day 1 "),
        "{}",
        shown(&terminal)
    );
}

#[test]
fn the_adventures_of_the_list_show_under_their_heading() {
    let mut app = details(&[]);
    let terminal = drawn(&mut app, 120, 40);
    let text = screen(&terminal);
    assert!(text.contains("Routes"), "{}", shown(&terminal));
    assert!(
        text.contains("p in Routes links one"),
        "{}",
        shown(&terminal)
    );
    app.adventures = vec![
        crate::tui::links::LinkedAdventure {
            id: crate::model::AdventureId(1),
            name: "Ridge Trail".to_owned(),
            status: crate::model::Status::Done,
            list: ListId(1),
        },
        crate::tui::links::LinkedAdventure {
            id: crate::model::AdventureId(2),
            name: "Other Trip".to_owned(),
            status: crate::model::Status::Planned,
            list: ListId(2),
        },
    ];
    let terminal = drawn(&mut app, 120, 40);
    let text = screen(&terminal);
    assert!(text.contains("1 adventure"), "{}", shown(&terminal));
    assert!(text.contains("Ridge Trail"), "{}", shown(&terminal));
    assert!(text.contains("done"), "{}", shown(&terminal));
    assert!(!text.contains("Other Trip"), "{}", shown(&terminal));
}

#[test]
fn details_without_a_selected_list_draw_an_empty_body() {
    let mut library = library();
    library.lists.clear();
    let mut app = App::new(library, FrameLayout::Maximal);
    app.list_view = ListView::Details;
    let lines = draw_details_into(&mut app);
    assert!(lines.is_empty());
}

/// Draws the details of `app` into a plain terminal and gives the rules back.
fn draw_details_into(app: &mut App) -> Vec<u16> {
    let mut terminal = Terminal::new(TestBackend::new(60, 20)).unwrap();
    let mut rules = Vec::new();
    terminal
        .draw(|frame| {
            rules = crate::tui::gear::draw::details::draw_details(frame, app, frame.area());
        })
        .unwrap();
    rules
}
