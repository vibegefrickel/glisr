//! The details of a list: the header stays, the pie with its legend, the note and the links.

use ratatui::style::Color;

use super::*;
use crate::model::{Link, LinkId, ListId};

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

/// The cells of the right pane that hold a Braille character, with their colours.
fn braille(terminal: &Terminal<TestBackend>, app: &App) -> Vec<Color> {
    let content = app.mouse.layout.content;
    (content.y..content.bottom())
        .flat_map(|y| (content.x..content.right()).map(move |x| (x, y)))
        .map(|(x, y)| cell(terminal, x, y))
        .filter(|cell| {
            cell.symbol()
                .chars()
                .next()
                .is_some_and(|symbol| ('\u{2801}'..='\u{28ff}').contains(&symbol))
        })
        .map(|cell| cell.fg)
        .collect()
}

#[test]
fn the_header_stays_and_the_pie_shows_each_category_in_its_colour() {
    let mut app = details(&[]);
    let terminal = drawn(&mut app, 120, 30);
    let content = app.mouse.layout.content;
    assert_eq!(
        content_row(&terminal, &app, content.y).trim(),
        "Bavarian Forest ★",
        "{}",
        shown(&terminal)
    );
    let colors = braille(&terminal, &app);
    for color in [Color::Blue, Color::Magenta, Color::Cyan] {
        assert!(colors.contains(&color), "{color:?}{}", shown(&terminal));
    }
    assert!(!screen(&terminal).contains('█') || screen(&terminal).contains("██ "));
}

#[test]
fn the_legend_shows_the_weight_and_the_share_of_each_category_and_the_total() {
    let mut app = details(&[]);
    let terminal = drawn(&mut app, 120, 30);
    let (_, shelter_y) = find(&terminal, "██ Shelter");
    let shelter = row_of(&terminal, shelter_y);
    assert!(
        shelter.contains("378 g") && shelter.contains("14 %"),
        "{}",
        shown(&terminal)
    );
    let (swatch_x, _) = find(&terminal, "██ Shelter");
    assert_eq!(cell(&terminal, swatch_x, shelter_y).fg, Color::Blue);
    let total = row_of(&terminal, shelter_y + 3);
    assert!(
        total.contains("total") && total.contains("2686 g"),
        "{}",
        shown(&terminal)
    );
    app.apply(Action::NextMeasure);
    let terminal = drawn(&mut app, 120, 30);
    assert!(
        row_of(&terminal, shelter_y + 3).contains("base"),
        "{}",
        shown(&terminal)
    );
}

#[test]
fn the_note_and_the_links_come_below_the_rule_of_the_pie() {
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
        row_of(&terminal, 28).contains("pie total"),
        "{}",
        shown(&terminal)
    );
}

#[test]
fn a_narrow_pane_shows_the_legend_without_the_pie() {
    let mut app = details(&[]);
    let terminal = drawn(&mut app, 60, 30);
    assert!(braille(&terminal, &app).is_empty(), "{}", shown(&terminal));
    assert!(
        screen(&terminal).contains("██ Shelter"),
        "{}",
        shown(&terminal)
    );
}

#[test]
fn a_short_pane_drops_the_pie_and_keeps_the_note_and_the_links() {
    let mut app = details(&[("Route", "https://example.org/route")]);
    let terminal = drawn(&mut app, 120, 14);
    assert!(braille(&terminal, &app).is_empty(), "{}", shown(&terminal));
    assert!(!screen(&terminal).contains("██ Shelter"));
    let text = screen(&terminal);
    assert!(text.contains("Three days on the ridge."), "{text}");
    assert!(text.contains("Links"), "{text}");
}
