//! The POIs on the screen: the section `Along the track` with the opening hours, the state of
//! a fetch, the marks on the braille map and the map after Enter.

use super::*;
use crate::{
    model::{AdventureId, Coordinate, NoteKind, Poi, PoiCategory},
    tui::routes::app::Stop,
};

fn poi(osm_id: &str, category: PoiCategory, at_m: u32, offset: f64) -> Poi {
    Poi {
        osm_id: osm_id.to_owned(),
        category,
        name: None,
        at: Coordinate {
            latitude: 50.0 + offset,
            longitude: 10.0 + offset,
        },
        at_m,
        off_m: 80,
        opening_hours: None,
    }
}

/// The ridge with a tap and a bakery along its tracked track.
pub(super) fn with_pois() -> App {
    let mut app = on_ridge();
    let tracked = app.adventures[0]
        .tracks
        .iter_mut()
        .find(|track| track.kind == TrackKind::Tracked)
        .unwrap();
    tracked.pois = vec![
        poi("node/1", PoiCategory::WaterTap, 12_400, 0.02),
        Poi {
            name: Some("Invented Bakery".to_owned()),
            opening_hours: Some("Mo-Sa 06:00-12:00".to_owned()),
            off_m: 400,
            ..poi("node/2", PoiCategory::Bakery, 38_900, 0.06)
        },
    ];
    app
}

/// The cell of `symbol` on the screen: the column and the row.
fn find(terminal: &Terminal<TestBackend>, symbol: char) -> Option<(usize, usize)> {
    rows(terminal).iter().enumerate().find_map(|(row, text)| {
        text.chars()
            .position(|character| character == symbol)
            .map(|column| (column, row))
    })
}

#[test]
fn the_section_lists_the_pois_with_their_opening_hours() {
    let mut app = with_pois();
    let text = screen(&drawn(&mut app, 120, 100));
    assert!(text.contains("Along the track"), "{text}");
    let tap = text.lines().find(|line| line.contains("km  12.4")).unwrap();
    assert!(tap.contains("tap       unnamed"), "{tap}");
    assert!(tap.contains("unnamed      "), "{tap}");
    assert!(tap.contains("  80 m off"), "{tap}");
    let bakery = text.lines().find(|line| line.contains("km  38.9")).unwrap();
    assert!(bakery.contains("bakery    Invented Bakery"), "{bakery}");
    assert!(bakery.contains("Mo-Sa 06:00-12:00  400 m off"), "{bakery}");
}

#[test]
fn the_section_names_the_state_of_the_fetch() {
    let mut app = on_ridge();
    let key = (AdventureId(1), TrackKind::Tracked);
    let text = screen(&drawn(&mut app, 120, 100));
    assert!(text.contains("Not fetched yet. r fetches them."), "{text}");
    app.pois.start(key, std::time::Instant::now());
    let text = screen(&drawn(&mut app, 120, 100));
    assert!(text.contains("Fetching the POIs…"), "{text}");
    app.pois.ended(key, None);
    let text = screen(&drawn(&mut app, 120, 100));
    assert!(text.contains("None along the track."), "{text}");
    let mut app = with_pois();
    app.pois.ended(key, Some("no network".to_owned()));
    app.pois
        .noted(key, Some("Overpass stopped early.".to_owned()));
    let text = screen(&drawn(&mut app, 120, 90));
    assert!(
        text.contains("The POIs do not load: no network. r fetches them again."),
        "{text}"
    );
    assert!(
        text.contains("Overpass stopped early. r fetches the POIs again."),
        "{text}"
    );
    assert!(text.contains("Invented Bakery"), "the stored POIs stay");
    // The view "planned" has no track with POIs, and a view without its track has none.
    app.apply(Action::NextView);
    let text = screen(&drawn(&mut app, 120, 100));
    assert!(!text.contains("Invented Bakery"), "{text}");
    app.select(0);
    app.view = View::Tracked;
    let text = screen(&drawn(&mut app, 120, 100));
    assert!(text.contains("No track, so no POIs."), "{text}");
}

#[test]
fn the_braille_map_marks_the_pois_and_enter_puts_one_in_the_centre() {
    let mut app = with_pois();
    let terminal = drawn(&mut app, 120, 100);
    let marks = rows(&terminal).join("").matches('•').count();
    assert_eq!(marks, 2);
    let (column, row) = find(&terminal, '•').unwrap();
    let cell = (u16::try_from(column).unwrap(), u16::try_from(row).unwrap());
    let color = terminal.backend().buffer()[cell].style().fg;
    assert_eq!(color, Some(crate::tui::routes::draw::pois::POI_COLOR));
    app.pane = Pane::Details;
    app.apply(Action::Down);
    app.apply(Action::Down);
    app.apply(Action::Enter);
    let terminal = drawn(&mut app, 120, 100);
    let (column, row) = find(&terminal, '◆').unwrap();
    let text = screen(&terminal);
    assert!(text.contains("◆ km  38.9"), "{text}");
    // The map spans the right pane between the rule above it and its own rule: the ◆ sits in its
    // middle.
    let rows = rows(&terminal);
    let bottom = rows.iter().position(|line| line.ends_with("──│")).unwrap();
    let top = rows[..bottom]
        .iter()
        .rposition(|line| line.ends_with("─┤"))
        .unwrap();
    let middle = usize::midpoint(top, bottom);
    assert!(row.abs_diff(middle) <= 1, "row {row}, middle {middle}");
    assert!(column > 60, "{column}");
    app.apply(Action::Back);
    let terminal = drawn(&mut app, 120, 100);
    assert_eq!(find(&terminal, '◆'), None);
}

#[test]
fn a_poi_beyond_the_box_after_enter_has_no_mark() {
    let mut app = with_pois();
    let tracked = app.adventures[0]
        .tracks
        .iter_mut()
        .find(|track| track.kind == TrackKind::Tracked)
        .unwrap();
    tracked.pois.insert(
        1,
        Poi {
            at: Coordinate {
                latitude: 49.98,
                longitude: 10.06,
            },
            ..poi("node/3", PoiCategory::WaterTap, 20_000, 0.0)
        },
    );
    app.pane = Pane::Details;
    app.apply(Action::Down);
    app.apply(Action::Enter);
    let terminal = drawn(&mut app, 120, 100);
    let text = screen(&terminal);
    assert!(text.contains("◆ km  12.4"), "{text}");
    // The bakery lies 4 km north-east of the tap and the third POI 4 km south-east, beyond the
    // box of 1500 m.
    assert_eq!(rows(&terminal).join("").matches('•').count(), 0);
}

#[test]
fn a_wide_pane_shows_the_areas_and_the_pois_side_by_side_and_the_cursor_takes_one_column() {
    let mut app = with_pois();
    app.pane = Pane::Details;
    // The stops: the heading of the areas, then the tap.
    app.detail_cursor = 1;
    let terminal = drawn(&mut app, 220, 60);
    let rows = rows(&terminal);
    let headings = rows
        .iter()
        .position(|row| row.contains("Protected areas") && row.contains(" │ Along the track"))
        .unwrap_or_else(|| panic!("{rows:#?}"));
    let tap = headings + 1;
    assert!(rows[tap].contains(" │ km  12.4"), "{}", rows[tap]);
    // The cell of `text` in `row`: one character per cell, also for a glyph.
    let column = |row: usize, text: &str| {
        let before = rows[row].split(text).next().unwrap();
        u16::try_from(before.chars().count()).unwrap()
    };
    let buffer = terminal.backend().buffer();
    let y = u16::try_from(tap).unwrap();
    let selected = frame::selection().bg.unwrap();
    assert_eq!(buffer[(column(tap, "km  12.4"), y)].bg, selected);
    // The column of the areas in the same row keeps its ground.
    let left = column(headings, "Protected areas");
    assert_ne!(buffer[(left, y)].bg, selected);
}

#[test]
fn a_wide_pane_shows_the_notes_and_the_post_trip_notes_side_by_side_and_a_narrow_one_stacks_them() {
    let mut app = on_ridge();
    let id = app.selected().unwrap().id;
    let ridge = app
        .adventures
        .iter_mut()
        .find(|adventure| adventure.id == id)
        .unwrap();
    ridge.notes = "Invented plan text".to_owned();
    ridge.post_notes = "Invented memory text".to_owned();
    app.pane = Pane::Details;
    let adventure = app.selected().unwrap().clone();
    app.detail_cursor = app
        .stops(&adventure)
        .iter()
        .position(|stop| *stop == Stop::Notes(NoteKind::After))
        .unwrap();
    // The notes stand near the end of the column.
    app.detail_scroll = usize::MAX;
    let terminal = drawn(&mut app, 220, 60);
    let wide = rows(&terminal);
    let headings = wide
        .iter()
        .position(|row| row.contains("Notes") && row.contains(" │ Post-trip notes"))
        .unwrap_or_else(|| panic!("{wide:#?}"));
    let texts = &wide[headings + 1];
    assert!(texts.contains("Invented plan text"), "{texts}");
    assert!(texts.contains(" │ Invented memory text"), "{texts}");
    // The cursor marks only the column of the post-trip notes.
    let column = |text: &str| {
        let before = wide[headings].split(text).next().unwrap();
        u16::try_from(before.chars().count()).unwrap()
    };
    let buffer = terminal.backend().buffer();
    let y = u16::try_from(headings).unwrap();
    let selected = frame::selection().bg.unwrap();
    assert_eq!(buffer[(column("Post-trip notes"), y)].bg, selected);
    assert_ne!(buffer[(column("Notes"), y)].bg, selected);
    // A narrow pane puts the post-trip notes under the notes.
    app.detail_scroll = usize::MAX;
    let narrow = rows(&drawn(&mut app, 100, 34));
    let heading = narrow
        .iter()
        .position(|row| row.contains("Post-trip notes"))
        .unwrap_or_else(|| panic!("{narrow:#?}"));
    assert!(!narrow[heading].contains(" │ "), "{}", narrow[heading]);
    assert!(
        narrow[heading + 1].contains("Invented memory text"),
        "{narrow:#?}"
    );
}
