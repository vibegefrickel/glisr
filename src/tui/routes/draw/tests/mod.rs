//! The screen of the Routes tab on a test terminal.

mod areas;
mod boxes;
mod edits;
mod icons;
mod legend;
mod links;
mod merge;
mod mouse;
mod pois;
mod profile;
mod tiles;
mod zoom;

use jiff::{Timestamp, tz::TimeZone};
use ratatui::{Terminal, backend::TestBackend, style::Color};
use tuilibr::terminal::start::Start;

use super::*;
use crate::tracks::shape::Shapes;
use crate::tui::routes::{
    app::{
        DetailBox,
        tests::{app, shape},
    },
    keys::Action,
};

/// Draws `app` on a terminal of `width` × `height` cells without pictures.
fn drawn(app: &mut App, width: u16, height: u16) -> Terminal<TestBackend> {
    let mut pictures = PictureCache::new(Start::without_kitty(), true);
    drawn_with(app, &mut pictures, width, height)
}

/// Draws `app` on a terminal of `width` × `height` cells with `pictures`.
fn drawn_with(
    app: &mut App,
    pictures: &mut PictureCache,
    width: u16,
    height: u16,
) -> Terminal<TestBackend> {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    let clock = Clock {
        now: Timestamp::UNIX_EPOCH,
        zone: TimeZone::UTC,
    };
    let mut tabs = TabBar::new(Tab::Routes);
    terminal
        .draw(|frame| draw(frame, app, pictures, &clock, &mut tabs))
        .unwrap();
    terminal
}

fn rows(terminal: &Terminal<TestBackend>) -> Vec<String> {
    frame::buffer::rows(terminal.backend().buffer())
}

fn screen(terminal: &Terminal<TestBackend>) -> String {
    rows(terminal).join("\n")
}

/// The screen of 100 x 34 cells with the column scrolled to its end, where the attribution of
/// the map stands. The scroll goes back to the top.
fn end_screen(app: &mut App, pictures: &mut PictureCache) -> String {
    app.detail_scroll = usize::MAX;
    let text = screen(&drawn_with(app, pictures, 100, 34));
    app.detail_scroll = 0;
    text
}

/// The rows of the top and the bottom border of the box `title`: the first row with the title
/// and the next row with a bottom border after it.
fn box_rows(rows: &[String], title: &str) -> Option<(usize, usize)> {
    let top = rows
        .iter()
        .position(|row| row.contains(&format!("╭─ {title} ")))?;
    let bottom = top + 1 + rows[top + 1..].iter().position(|row| row.contains("╰─"))?;
    Some((top, bottom))
}

/// The app with the cursor on the done trip with both tracks.
fn on_ridge() -> App {
    let mut app = app();
    app.select(2);
    app
}

/// The colours of the braille dots on the screen.
fn dot_colors(terminal: &Terminal<TestBackend>) -> Vec<Color> {
    let buffer = terminal.backend().buffer();
    buffer
        .content()
        .iter()
        .filter(|cell| {
            cell.symbol()
                .chars()
                .next()
                .is_some_and(|character| ('\u{2801}'..='\u{28ff}').contains(&character))
        })
        .filter_map(|cell| cell.style().fg)
        .collect()
}

#[test]
fn the_list_shows_both_groups_with_their_counts_and_a_joined_rule() {
    let mut app = on_ridge();
    let terminal = drawn(&mut app, 100, 34);
    let rows = rows(&terminal);
    assert!(rows[0].starts_with("╭─ Adventures ─"), "{}", rows[0]);
    assert!(rows[0].contains("╭─ Details ─"), "{}", rows[0]);
    assert!(
        rows[1].starts_with("│Planned                         2 │"),
        "{}",
        rows[1]
    );
    assert!(
        rows[2].starts_with("│\u{f0d7f}  Valley Walk "),
        "{}",
        rows[2]
    );
    assert!(
        rows[3].starts_with("│   14 Jun 2026 · 24.5 km · ↑640 m "),
        "{}",
        rows[3]
    );
    assert!(rows[5].starts_with("│   no date "), "{}", rows[5]);
    assert!(rows[6].starts_with("├──"), "{}", rows[6]);
    assert!(rows[7].starts_with("│Done "), "{}", rows[7]);
    assert!(
        rows[9].starts_with("│   62.1 km · ↑640 m · 3 days "),
        "{}",
        rows[9]
    );
    assert!(rows[11].starts_with("│   1 day "), "{}", rows[11]);
    assert_eq!(app.mouse.layout.entries.len(), 4);
}

#[test]
fn the_header_holds_the_adventure_its_facets_and_its_tracks_and_the_map_follows() {
    let mut app = on_ridge();
    app.transports = vec![crate::tui::transport::app::tests::ridge_transport(false)];
    let terminal = drawn(&mut app, 100, 34);
    let rows = rows(&terminal);
    assert!(
        rows[1].contains("│    Ridge Trail · 18–20 May 2026 · Example Village "),
        "{}",
        rows[1]
    );
    // The status shows nowhere: the list groups the adventures by it.
    assert!(!rows[1].contains("done"), "{}", rows[1]);
    // Without pictures, the glyph of the activity stands on the second row of the header.
    // The facets, then the time of the transport there.
    assert!(
        rows[2].contains("│ \u{f0d7f}  hike · multi-day · solo · transport "),
        "{}",
        rows[2]
    );
    assert!(
        rows[3].contains("│    ━ planned  60.0 km · ↑640 m ↓610 m "),
        "{}",
        rows[3]
    );
    assert!(
        rows[4].contains("│    ━ tracked  62.1 km · ↑640 m ↓610 m · 5:00 h, moving"),
        "{}",
        rows[4]
    );
    assert!(!rows[2].contains("Tab"), "{}", rows[2]);
    assert!(rows[5].ends_with("┤"), "{}", rows[5]);
    // The box of the map follows the rule of the header, without a second rule.
    assert!(rows[6].contains("│╭─ Map ─"), "{}", rows[6]);
    assert!(!rows[6].ends_with("┤"), "{}", rows[6]);
    // The header shows no trips: `gt` opens them.
    assert!(!rows.iter().any(|row| row.contains(" out ")), "{rows:#?}");
}

#[test]
fn the_header_of_a_trip_in_parts_names_each_part_and_their_kind() {
    let mut app = on_ridge();
    let index = app.order[app.cursor];
    let day = |day| jiff::civil::date(2026, 5, day);
    let ridge = &mut app.adventures[index];
    ridge.parts = vec![(day(2), day(3)), (day(16), day(17))];
    (ridge.start_date, ridge.end_date) = (Some(day(2)), Some(day(17)));
    let terminal = drawn(&mut app, 100, 34);
    let rows = rows(&terminal);
    assert!(
        rows[1].contains("Ridge Trail · 2–3 May, 16–17 May 2026 · "),
        "{}",
        rows[1]
    );
    assert!(
        rows[2].contains("hike · overnighter ×2 · solo"),
        "{}",
        rows[2]
    );
}

#[test]
fn a_low_pane_gets_the_short_header_and_the_facets_and_tracks_in_the_column() {
    let mut app = on_ridge();
    // The pane has 7 rows, one row fewer than the full header needs.
    let rows = rows(&drawn(&mut app, 100, 11));
    assert!(
        rows[1].contains("│ Ridge Trail · 18–20 May 2026 · Example Village "),
        "{rows:#?}"
    );
    assert!(!rows[1].contains("done"), "{}", rows[1]);
    assert!(rows[2].ends_with("┤"), "{}", rows[2]);
    assert!(rows[3].contains("│ hike · multi-day · solo "), "{rows:#?}");
    assert!(rows[4].contains("│ ━ planned  60.0 km"), "{rows:#?}");
    assert!(rows[5].contains("│ ━ tracked  62.1 km"), "{rows:#?}");
    assert!(!rows[3].contains("Tab"), "{rows:#?}");
}

/// The braille dots of the box `title` in the colour `color`: `true` for a dimmed dot. A box
/// without the focus dims all its cells.
fn dims_of(terminal: &Terminal<TestBackend>, title: &str, color: Color) -> Vec<bool> {
    let buffer = terminal.backend().buffer();
    let (top, bottom) = box_rows(&rows(terminal), title).unwrap();
    let width = usize::from(buffer.area.width);
    buffer.content()[(top + 1) * width..bottom * width]
        .iter()
        .filter(|cell| {
            cell.symbol()
                .chars()
                .next()
                .is_some_and(|character| ('\u{2801}'..='\u{28ff}').contains(&character))
        })
        .filter(|cell| cell.style().fg == Some(color))
        .map(|cell| cell.style().add_modifier.contains(Modifier::DIM))
        .collect()
}

#[test]
fn the_tracked_track_draws_red_over_the_dimmed_planned_track() {
    let mut app = on_ridge();
    // A box without the focus dims all its cells, so the Map box takes the focus.
    app.focus(DetailBox::Map);
    app.pane = Pane::Details;
    // At this size, the end of the planned track falls into a cell without the tracked track.
    let terminal = drawn(&mut app, 100, 38);
    // The planned track has one more point than the tracked track, so one end shows blue.
    let red = dims_of(&terminal, "Map", TRACKED_COLOR);
    assert!(!red.is_empty() && red.iter().all(|&dim| !dim), "{red:?}");
    let blue = dims_of(&terminal, "Map", PLANNED_COLOR);
    assert!(!blue.is_empty() && blue.iter().all(|&dim| dim), "{blue:?}");
    // The profile draws both curves in the same styles.
    app.focus(DetailBox::Elevation);
    let terminal = drawn(&mut app, 100, 38);
    let red = dims_of(&terminal, "Elevation", TRACKED_COLOR);
    assert!(!red.is_empty() && red.iter().all(|&dim| !dim), "{red:?}");
    let blue = dims_of(&terminal, "Elevation", PLANNED_COLOR);
    assert!(!blue.is_empty() && blue.iter().all(|&dim| dim), "{blue:?}");
}

#[test]
fn a_planned_track_alone_draws_in_full_blue() {
    let mut app = app();
    let id = app.selected().unwrap().id;
    app.store_shapes(
        id,
        Shapes {
            planned: Some(shape(10, 50.0)),
            ..Shapes::default()
        },
    );
    app.focus(DetailBox::Map);
    app.pane = Pane::Details;
    let terminal = drawn(&mut app, 100, 38);
    let blue = dims_of(&terminal, "Map", PLANNED_COLOR);
    assert!(!blue.is_empty() && blue.iter().all(|&dim| !dim), "{blue:?}");
    assert!(dims_of(&terminal, "Map", TRACKED_COLOR).is_empty());
    let text = screen(&terminal);
    assert_eq!(text.matches("━━ ↑").count(), 1, "{text}");
    assert!(!text.contains("Elevation of"), "{text}");
}

#[test]
fn the_header_the_map_and_the_lines_below_scroll_as_one_column() {
    let mut app = on_ridge();
    let terminal = drawn(&mut app, 100, 34);
    let text = screen(&terminal);
    assert!(text.contains("━━ ↑ 640 m ↓ 610 m · 300–940 m"), "{text}");
    assert!(!text.contains("Elevation of"), "{text}");
    assert!(!text.contains("https://example.org/tour"), "{text}");
    app.apply(Action::Enter);
    app.focus(DetailBox::Notes);
    let text = screen(&drawn(&mut app, 100, 34));
    assert!(
        text.contains("Water at the hut. The second spring is dry in summer."),
        "{text}"
    );
    assert!(text.contains("─ Notes "), "{text}");
    app.apply(Action::Last);
    let text = screen(&drawn(&mut app, 100, 34));
    assert!(text.contains("https://example.org/tour"), "{text}");
    assert!(!text.contains("Tour  https"), "a link shows only its URL");
    assert!(text.contains("Post-trip notes"), "{text}");
    app.apply(Action::First);
    let text = screen(&drawn(&mut app, 100, 34));
    assert!(text.contains("18–20 May 2026"), "{text}");
}

#[test]
fn a_track_without_a_shape_says_so() {
    let mut app = app();
    let text = screen(&drawn(&mut app, 100, 34));
    assert_eq!(text.matches("Loading the tracks…").count(), 2, "{text}");
    let id = app.selected().unwrap().id;
    app.store_shapes(id, Shapes::default());
    let text = screen(&drawn(&mut app, 100, 34));
    assert!(
        text.contains("The planned track has no elevations."),
        "{text}"
    );
    app.select(1);
    let text = screen(&drawn(&mut app, 100, 34));
    assert!(text.contains("No track yet."), "{text}");
}

#[test]
fn a_track_that_does_not_load_shows_its_error_in_the_map_and_the_profile() {
    let mut app = app();
    let id = app.selected().unwrap().id;
    let mut shapes = Shapes::default();
    shapes.set(TrackKind::Planned, Err("no GPX root".to_owned()));
    app.store_shapes(id, shapes);
    let text = screen(&drawn(&mut app, 100, 34));
    let expected = "The planned track does not load: no GPX root";
    assert_eq!(text.matches(expected).count(), 2, "{text}");
    assert!(!text.contains("has no elevations"), "{text}");
}

#[test]
fn an_empty_store_and_a_filter_without_a_match_show_a_note() {
    let mut empty = App::new(Vec::new(), frame::Layout::Maximal);
    let text = screen(&drawn(&mut empty, 100, 20));
    assert!(text.contains("No adventures yet. a adds one"), "{text}");
    let mut app = app();
    app.set_filter("nothing");
    let text = screen(&drawn(&mut app, 100, 20));
    assert!(text.contains("No adventure matches the filter."), "{text}");
}

#[test]
fn the_bar_names_the_adventure_and_the_message_row_shows_the_filter() {
    let mut app = on_ridge();
    let lines = rows(&drawn(&mut app, 100, 34));
    assert!(lines[32].contains(" NORMAL "), "{}", lines[32]);
    assert!(lines[32].contains("Ridge Trail"), "{}", lines[32]);
    app.apply(Action::Filter);
    app.filter_key(crossterm::event::KeyEvent::from(
        crossterm::event::KeyCode::Char('v'),
    ));
    let lines = rows(&drawn(&mut app, 100, 34));
    assert!(lines[32].contains(" FILTER "), "{}", lines[32]);
    assert!(lines[33].starts_with(" /v"), "{}", lines[33]);
    app.overlay = None;
    app.status.error = Some("The tracked track does not load".to_owned());
    let lines = rows(&drawn(&mut app, 100, 34));
    assert!(
        lines[33].contains("The tracked track does not load"),
        "{}",
        lines[33]
    );
}

#[test]
fn the_help_shows_over_the_panes() {
    let mut app = on_ridge();
    app.apply(Action::Help);
    let text = screen(&drawn(&mut app, 100, 34));
    assert!(text.contains("Routes keys"), "{text}");
}

#[test]
fn the_minimal_layout_has_a_divider_and_no_boxes() {
    let mut app = on_ridge();
    app.apply(Action::ToggleLayout);
    let text = screen(&drawn(&mut app, 100, 34));
    assert!(!text.contains("Adventures"), "{text}");
    assert!(text.contains("Planned"), "{text}");
    assert!(text.contains("Ridge Trail"), "{text}");
}

#[test]
fn a_short_pane_keeps_the_header_and_a_small_map_box_in_the_column() {
    let mut app = on_ridge();
    let rows = rows(&drawn(&mut app, 100, 14));
    assert!(rows.join("\n").contains("18–20 May 2026"), "{rows:#?}");
    // The box of the map keeps four rows of dots and scrolls with the column.
    let (top, bottom) = box_rows(&rows, "Map").unwrap_or_else(|| panic!("{rows:#?}"));
    assert_eq!(bottom - top, 5, "{rows:#?}");
}

#[test]
fn no_size_of_the_screen_panics() {
    for width in (0..70).step_by(3) {
        for height in 0..24 {
            let mut app = on_ridge();
            drawn(&mut app, width, height);
            app.apply(Action::Enter);
            app.apply(Action::Last);
            drawn(&mut app, width, height);
        }
    }
}

#[test]
fn the_map_leaves_the_profile_its_rows() {
    // A profile of one legend line takes 13 rows, and 7 rows at least.
    let profile = (13, 7);
    assert_eq!(details::map_rows(34, 28, profile), 15);
    assert_eq!(details::map_rows(44, 38, profile), 25);
    assert_eq!(details::map_rows(60, 54, profile), 40, "two thirds at most");
    assert_eq!(
        details::map_rows(26, 20, profile),
        12,
        "the map keeps 12 rows"
    );
    assert_eq!(
        details::map_rows(24, 18, profile),
        11,
        "the profile keeps its fewest rows"
    );
    assert_eq!(
        details::map_rows(12, 6, profile),
        6,
        "a short pane keeps a map box of four rows and its borders"
    );
}

#[test]
fn a_scroll_into_the_map_moves_it_up_one_row() {
    let mut app = on_ridge();
    let whole = rows(&drawn(&mut app, 100, 34));
    // Below the full header, the column starts with the top border of the map box.
    app.detail_scroll = 1;
    let cut = rows(&drawn(&mut app, 100, 34));
    assert_eq!(app.detail_scroll, 1);
    let (top, bottom) = box_rows(&whole, "Map").unwrap();
    assert_eq!(top, 6);
    assert!(bottom > 15, "{bottom}");
    assert_eq!(
        box_rows(&cut, "Map"),
        None,
        "the top border of the map is cut"
    );
    // The details pane takes the right part of each row. The rows 1 to 5 are the header with
    // its rule, which does not scroll.
    let tail = |row: &String| {
        let cells: Vec<char> = row.chars().collect();
        cells[cells.len() - 64..].iter().collect::<String>()
    };
    for row in top + 1..=bottom {
        assert_eq!(tail(&cut[row - 1]), tail(&whole[row]), "row {row}");
    }
}
