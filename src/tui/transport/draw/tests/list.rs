//! The list of the Transport tab: the pinned search, the scroll, the selection, the icons and the minimal layouts.

use super::*;

/// The cell of the Kitty tests.
const CELL: CellSize = CellSize {
    width: 10,
    height: 20,
};

#[test]
fn the_search_stays_at_the_top_and_the_transports_show_two_rows_each() {
    let mut app = app();
    let text = screen(&mut app, 30);
    assert!(text.contains("from home, Ashford"), "{text}");
    assert!(
        text.contains("to   a place, as Bern tomorrow around 11"),
        "{text}"
    );
    assert!(text.contains("     departs now"), "{text}");
    assert!(text.contains("Ashford ⇄ Example Village"), "{text}");
    assert!(
        text.contains("Mon 18 May 06:12 · back…  Ridge Trail"),
        "{text}"
    );
    assert!(text.contains("Mon 1 Jun 08:00 · 1:48 h · direct"), "{text}");
    assert!(
        text.contains("Sat 6 Sep 16:00 · 1:48 h…   Heath Day"),
        "{text}"
    );
    assert_eq!(app.layout.entries.len(), 4);
    assert_eq!(app.layout.search.height, 3);
    assert!(text.contains("Transports"), "{text}");
}

#[test]
fn only_the_transports_scroll_and_the_search_stays() {
    let mut app = app();
    app.apply(Action::Last);
    let text = screen(&mut app, 12);
    assert!(text.contains("from home, Ashford"), "{text}");
    assert!(text.contains("Stop 5"), "{text}");
    assert!(!text.contains("Stop 3"), "{text}");
    assert_eq!(app.scroll % 2, 0);
    assert!(app.layout.entries.iter().all(|(cursor, _)| *cursor > 2));
}

#[test]
fn the_selected_search_paints_the_ground_of_each_row_and_no_dim_text() {
    let mut pictures = PictureCache::new(Start::without_kitty(), true);
    for (pane, ground) in [
        (Pane::List, frame::selection()),
        (Pane::Detail, frame::unfocused_selection()),
    ] {
        let mut app = app();
        app.cursor = 0;
        app.pane = pane;
        let terminal = drawn(&mut app, &mut pictures, 140, 30);
        let search = app.layout.search;
        let buffer = terminal.backend().buffer();
        for y in search.y..search.bottom() {
            for x in search.x..search.right() {
                let cell = &buffer[(x, y)];
                assert_eq!(cell.bg, ground.bg.unwrap(), "{pane:?} {x} {y}");
                assert_ne!(cell.fg, frame::dim().fg.unwrap(), "{pane:?} {x} {y}");
            }
        }
    }
}

#[test]
fn the_search_shows_its_cursor_and_the_completion_while_it_takes_the_keys() {
    let mut app = app();
    app.apply(Action::EditSearch);
    app.search_key(&KeyEvent::from(KeyCode::Char('A')));
    let text = screen(&mut app, 30);
    assert!(text.contains("to   Ashford"), "{text}");
    assert!(
        text.contains("tab from / to · → completion · ↑ ↓ day"),
        "{text}"
    );
    app.search_key(&KeyEvent::from(KeyCode::Tab));
    app.search_key(&KeyEvent::from(KeyCode::Char('B')));
    let text = screen(&mut app, 30);
    assert!(text.contains("from Brookmere"), "{text}");
}

#[test]
fn the_minimal_layout_a_hidden_list_and_an_empty_list() {
    let mut app = app();
    app.apply(Action::ToggleLayout);
    let text = screen(&mut app, 30);
    assert!(!text.contains("Transports"), "{text}");
    assert!(text.contains("Stop 3"), "{text}");
    app.apply(Action::ToggleList);
    let text = screen(&mut app, 30);
    assert!(!text.contains("from Ashford"), "{text}");
    let mut empty = bare_app();
    let text = screen(&mut empty, 30);
    assert!(text.contains("No saved transport yet."), "{text}");
    assert!(text.contains("a saves a result."), "{text}");
    let text = screen(&mut empty, 7);
    assert!(text.contains("departs now"), "{text}");
    assert!(!text.contains("No saved transport"), "{text}");
    let mut results = bare_app();
    results.results = Some(Results {
        edges: crate::model::Neighbours::default(),
        search: list_search(),
        found: vec![found("2026-05-18T06:12:00Z", "2026-05-18T08:00:00Z")],
        cursor: 0,
    });
    let text = screen(&mut results, 30);
    assert!(text.contains("Results"), "{text}");
}

#[test]
fn each_whole_transport_shows_the_icon_of_the_kind_that_takes_the_most_time() {
    let mut app = app();
    for leg in &mut app.transports[1].there.itinerary.legs {
        leg.mode = "BUS".to_owned();
    }
    let ridge = &mut app.transports[2];
    ridge.there.itinerary.legs.clear();
    ridge.back = None;
    let mut pictures = PictureCache::new(Start::for_kitty(CELL), true);
    drawn(&mut app, &mut pictures, 140, 30);
    let placed = pictures.placed();
    let icons: Vec<_> = placed.iter().map(|(key, _)| key.icon).collect();
    assert_eq!(icons.len(), 4, "{placed:?}");
    for icon in [Icon::Train, Icon::Bus, Icon::Path] {
        assert!(icons.contains(&icon), "{icon:?}: {icons:?}");
    }
    assert!(
        placed.iter().all(|(_, cells)| cells.height == 2),
        "{placed:?}"
    );
    // The header of the selected bus transport shows the bus in the box of 4 rows.
    app.select_transport(app.transports[1].id);
    drawn(&mut app, &mut pictures, 140, 30);
    let header: Vec<_> = pictures
        .placed()
        .into_iter()
        .filter(|(_, cells)| cells.height == 4)
        .map(|(key, _)| key.icon)
        .collect();
    assert_eq!(header, [Icon::Bus]);
    // An odd pane draws no cut entry: the picture of a cut entry cannot clip.
    let mut pictures = PictureCache::new(Start::for_kitty(CELL), true);
    drawn(&mut app, &mut pictures, 140, 12);
    assert_eq!(app.layout.entries.len(), 2);
    assert_eq!(pictures.placed().len(), 2);
}
