//! The screen of the Routes tab on a test terminal.

mod areas;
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
    app::{View, tests::app},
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

/// The rows of the rule under the map. The border of the pane ends it with `│`, and the rule
/// under the header ends with `┤`.
fn map_rules(text: &str) -> usize {
    text.lines().filter(|row| row.ends_with("──│")).count()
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
fn the_header_shows_the_adventure_its_facets_its_tracks_and_the_legend() {
    let mut app = on_ridge();
    let terminal = drawn(&mut app, 100, 34);
    let rows = rows(&terminal);
    // Without pictures, the glyph of the activity stands on the second row of the header.
    assert!(rows[1].contains("│    Ridge Trail "), "{}", rows[1]);
    assert!(rows[1].ends_with(" done │"), "{}", rows[1]);
    assert!(
        rows[2].contains("│ \u{f0d7f}  18–20 May 2026 · Example Village "),
        "{}",
        rows[2]
    );
    assert!(
        rows[3].contains("│    hike · multi-day · solo "),
        "{}",
        rows[3]
    );
    assert!(rows[5].ends_with("┤"), "{}", rows[5]);
    assert!(
        rows[6].contains("│ planned  60.0 km · ↑640 m ↓610 m "),
        "{}",
        rows[6]
    );
    assert!(
        rows[7].contains("│ tracked  62.1 km · ↑640 m ↓610 m · 5:00 h, moving 4:00 h "),
        "{}",
        rows[7]
    );
    assert!(rows[8].contains("│ ━ planned  ━ tracked "), "{}", rows[8]);
    assert!(rows[8].ends_with(" Tab: both ▸ │"), "{}", rows[8]);
    assert!(rows[9].ends_with("┤"), "{}", rows[9]);
    assert!(!rows[10].contains('┌'), "{}", rows[10]);
    assert_eq!(map_rules(&rows.join("\n")), 1, "{rows:#?}");
}

#[test]
fn the_trips_take_the_fourth_header_row_and_the_column_keeps_its_rows() {
    let mut app = on_ridge();
    app.trips = vec![crate::tui::transport::app::tests::ridge_trip(
        crate::model::Direction::Outbound,
    )];
    let rows = rows(&drawn(&mut app, 100, 34));
    assert!(rows[4].contains("│    out "), "{}", rows[4]);
    assert!(rows[5].ends_with("┤"), "{}", rows[5]);
    assert!(rows[6].contains("│ planned  60.0 km"), "{}", rows[6]);
    assert!(rows[8].contains("│ ━ planned  ━ tracked "), "{}", rows[8]);
    assert_eq!(rows.iter().filter(|row| row.contains(" out ")).count(), 1);
}

#[test]
fn a_low_pane_gets_the_short_header_and_the_dates_and_trips_in_the_column() {
    let mut app = on_ridge();
    app.trips = vec![crate::tui::transport::app::tests::ridge_trip(
        crate::model::Direction::Outbound,
    )];
    // The pane has 7 rows, one row fewer than the full header needs.
    let rows = rows(&drawn(&mut app, 100, 11));
    assert!(
        rows[1].contains("│ Ridge Trail · hike · multi-day · solo "),
        "{rows:#?}"
    );
    assert!(rows[1].ends_with(" done │"), "{}", rows[1]);
    assert!(rows[2].ends_with("┤"), "{}", rows[2]);
    assert!(
        rows[3].contains("│ 18–20 May 2026 · Example Village "),
        "{rows:#?}"
    );
    assert!(rows[4].contains("│ planned  60.0 km"), "{rows:#?}");
    assert!(rows[6].contains("│ out "), "{rows:#?}");
}

#[test]
fn the_map_draws_the_track_of_the_view_on_top() {
    let mut app = on_ridge();
    let terminal = drawn(&mut app, 100, 34);
    let colors = dot_colors(&terminal);
    assert!(colors.contains(&TRACKED_COLOR), "{colors:?}");
    // The planned track has one more point than the tracked track, so one end shows blue.
    assert!(colors.contains(&PLANNED_COLOR), "{colors:?}");
    app.apply(Action::NextView);
    let terminal = drawn(&mut app, 100, 34);
    let colors = dot_colors(&terminal);
    assert!(colors.contains(&PLANNED_COLOR), "{colors:?}");
    assert!(!colors.contains(&TRACKED_COLOR), "{colors:?}");
    assert!(screen(&terminal).contains("━━ Elevation of the planned track"));
    app.apply(Action::NextView);
    let terminal = drawn(&mut app, 100, 34);
    let dim = frame::dim().fg.unwrap();
    let colors = dot_colors(&terminal);
    assert!(colors.contains(&dim), "{colors:?}");
    assert!(!colors.contains(&PLANNED_COLOR), "{colors:?}");
}

#[test]
fn the_header_the_map_and_the_lines_below_scroll_as_one_column() {
    let mut app = on_ridge();
    let terminal = drawn(&mut app, 100, 34);
    let text = screen(&terminal);
    assert!(text.contains("━━ Elevation of the tracked track"), "{text}");
    // The legend does not fit the pane, so its numbers take a second line.
    assert!(text.contains("   ↑ 640 m ↓ 610 m · 300–940 m"), "{text}");
    assert!(text.contains("Tab: both"), "{text}");
    assert!(!text.contains("https://example.org/tour"), "{text}");
    app.apply(Action::Enter);
    app.apply(Action::Down);
    app.apply(Action::Down);
    let text = screen(&drawn(&mut app, 100, 34));
    assert!(
        text.contains("Water at the hut. The second spring is dry in summer."),
        "{text}"
    );
    assert!(text.contains("Protected areas"), "{text}");
    app.apply(Action::Last);
    let text = screen(&drawn(&mut app, 100, 34));
    assert!(text.contains("Tour  https://example.org/tour"), "{text}");
    assert!(text.contains("Post-trip notes"), "{text}");
    app.apply(Action::First);
    let text = screen(&drawn(&mut app, 100, 34));
    assert!(text.contains("Tab: both"), "{text}");
}

#[test]
fn a_view_without_its_track_and_a_track_without_a_shape_say_so() {
    let mut app = app();
    app.view = View::Tracked;
    let text = screen(&drawn(&mut app, 100, 34));
    assert!(
        text.contains("No tracked track. Tab shows the other track."),
        "{text}"
    );
    app.view = View::Both;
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
fn a_short_pane_drops_the_map_before_the_header() {
    let mut app = on_ridge();
    let text = screen(&drawn(&mut app, 100, 14));
    assert!(text.contains("Tab: both ▸"), "{text}");
    assert!(!text.contains("┌──"), "{text}");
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
        0,
        "a short pane drops the map"
    );
}

#[test]
fn a_scroll_into_the_map_moves_it_up_one_row() {
    let mut app = on_ridge();
    drawn(&mut app, 100, 34);
    // The column has three rows and a rule above the map, so the map starts at its row 4.
    app.detail_scroll = 4;
    let whole = screen(&drawn(&mut app, 100, 34));
    app.detail_scroll = 5;
    let cut = screen(&drawn(&mut app, 100, 34));
    assert_eq!(app.detail_scroll, 5);
    assert_eq!(map_rules(&cut), 1, "{cut}");
    // The details pane takes the right part of each row.
    let tail = |row: &str| row.chars().rev().take(60).collect::<String>();
    let rows = |text: &str| text.lines().map(tail).collect::<Vec<_>>();
    let (whole, cut) = (rows(&whole), rows(&cut));
    let rule = whole.iter().position(|row| row.starts_with("│──")).unwrap();
    assert!(rule > 10);
    // The rows 1 to 5 are the header with its rule, which does not scroll.
    for row in 7..rule {
        assert_eq!(cut[row - 1], whole[row], "row {row}");
    }
}
