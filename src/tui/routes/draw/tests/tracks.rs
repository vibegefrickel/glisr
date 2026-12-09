//! The full colour of both tracks, the scroll of the column and the tracks that miss a shape.

use super::*;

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
        .map(|cell| {
            cell.style()
                .add_modifier
                .contains(ratatui::style::Modifier::DIM)
        })
        .collect()
}

#[test]
fn both_tracks_draw_in_full_colour_without_a_dim() {
    let mut app = on_ridge();
    // A box without the focus dims all its cells, so the Map box takes the focus.
    app.focus(DetailBox::Map);
    app.pane = Pane::Details;
    // At this size, the end of the planned track falls into a cell without the tracked track.
    let terminal = drawn(&mut app, 100, 38);
    // The planned track has one more point than the tracked track, so one end shows magenta.
    let tracked = dims_of(&terminal, "Map", TRACKED_COLOR);
    assert!(
        !tracked.is_empty() && tracked.iter().all(|&dim| !dim),
        "{tracked:?}"
    );
    let planned = dims_of(&terminal, "Map", PLANNED_COLOR);
    assert!(
        !planned.is_empty() && planned.iter().all(|&dim| !dim),
        "{planned:?}"
    );
    // The profile draws both curves in the same styles.
    app.focus(DetailBox::Elevation);
    let terminal = drawn(&mut app, 100, 38);
    let tracked = dims_of(&terminal, "Elevation", TRACKED_COLOR);
    assert!(
        !tracked.is_empty() && tracked.iter().all(|&dim| !dim),
        "{tracked:?}"
    );
    let planned = dims_of(&terminal, "Elevation", PLANNED_COLOR);
    assert!(
        !planned.is_empty() && planned.iter().all(|&dim| !dim),
        "{planned:?}"
    );
}

#[test]
fn a_planned_track_alone_draws_in_full_magenta() {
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
    let planned = dims_of(&terminal, "Map", PLANNED_COLOR);
    assert!(
        !planned.is_empty() && planned.iter().all(|&dim| !dim),
        "{planned:?}"
    );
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
