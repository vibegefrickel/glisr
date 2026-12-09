//! The boxes of the details on the screen: the grid and the one column, the accent border of the
//! focus, the contents of the transport, the forecast, the links and the packing list, and the
//! credits after the last box.

use ratatui::layout::Position;

use super::*;
use crate::{
    model::{Grams, ListId},
    tui::{links::PackingList, transport::app::tests::ridge_transport},
};

/// The row of each title of a box on the screen, in the order of the rows.
fn titles(rows: &[String]) -> Vec<(usize, &'static str)> {
    let mut found: Vec<(usize, &'static str)> = DetailBox::ALL
        .iter()
        .filter_map(|target| {
            let title = target.title();
            let marker = format!("╭─ {title} ");
            rows.iter()
                .position(|row| row.contains(&marker))
                .map(|row| (row, title))
        })
        .collect();
    found.sort_unstable();
    found
}

/// The colour of the top left corner of the box `title` on the screen.
fn corner_color(terminal: &Terminal<TestBackend>, title: &str) -> Option<Color> {
    let rows = rows(terminal);
    let marker = format!("╭─ {title} ");
    let (y, row) = rows
        .iter()
        .enumerate()
        .find(|(_, row)| row.contains(&marker))?;
    let x = row.split(&marker).next()?.chars().count();
    let at = Position::new(u16::try_from(x).ok()?, u16::try_from(y).ok()?);
    terminal.backend().buffer()[at].fg.into()
}

#[test]
fn a_wide_pane_puts_the_boxes_in_a_grid_of_two_columns() {
    let mut app = on_ridge();
    let rows = rows(&drawn(&mut app, 220, 140));
    assert!(app.detail_grid);
    let titles = titles(&rows);
    let row_of = |title: &str| titles.iter().find(|(_, each)| *each == title).unwrap().0;
    for (left, right) in [
        ("Water", "Water gaps"),
        ("Food", "Stay & go"),
        ("Sights", "Protected areas"),
        ("Transport", "Forecast"),
        ("Packing list", "Links"),
        ("Notes", "Post-trip notes"),
    ] {
        assert_eq!(row_of(left), row_of(right), "{left} and {right}: {rows:#?}");
        let line = &rows[row_of(left)];
        assert!(line.find(left) < line.find(right), "{line}");
    }
    assert!(row_of("Map") < row_of("Elevation profile"));
    assert!(row_of("Elevation profile") < row_of("Water"));
    assert!(row_of("Water gaps") < row_of("Stay & go"));
    assert!(row_of("Stay & go") < row_of("Protected areas"));
    assert!(row_of("Protected areas") < row_of("Transport"));
    assert!(row_of("Links") < row_of("Notes"));
    // The two boxes of a row share the height of the taller one.
    let bottom = |title: &str| {
        row_of(title)
            + 1
            + rows[row_of(title) + 1..]
                .iter()
                .position(|row| row.contains("╰─"))
                .unwrap()
    };
    assert_eq!(bottom("Water") + 1, row_of("Food"));
    assert_eq!(bottom("Food") + 1, row_of("Sights"));
    assert_eq!(bottom("Protected areas") + 1, row_of("Transport"));
    for (title, boxes) in [("Water", 2), ("Protected areas", 2), ("Notes", 2)] {
        let last = &rows[bottom(title)];
        assert_eq!(last.matches("╰─").count(), boxes, "{title}: {last}");
    }
    assert!(
        rows.iter().any(|row| row.contains("No weather data")),
        "{rows:#?}"
    );
}

#[test]
fn a_narrow_pane_stands_the_boxes_in_one_column_in_reading_order() {
    let mut app = on_ridge();
    app.pane = Pane::Details;
    // The column scrolls to the last box, so the column shows its end.
    app.focus(DetailBox::PostNotes);
    let first = rows(&drawn(&mut app, 100, 120));
    assert!(!app.detail_grid);
    let order: Vec<&str> = titles(&first).into_iter().map(|(_, title)| title).collect();
    let expected: Vec<&str> = DetailBox::ALL.iter().map(|target| target.title()).collect();
    let shown = &expected[expected.len() - order.len()..];
    assert_eq!(order, shown, "{first:#?}");
    assert!(order.len() >= 6, "{first:#?}");
}

#[test]
fn the_focused_box_gets_the_accent_and_the_unfocused_pane_none() {
    let mut app = on_ridge();
    let dim = Some(frame::box_color(false));
    let accent = Some(frame::accent());
    let terminal = drawn(&mut app, 220, 120);
    // The list has the focus, so no box shows the accent.
    for target in DetailBox::ALL {
        assert_ne!(
            corner_color(&terminal, target.title()),
            accent,
            "{target:?}"
        );
    }
    app.apply(Action::Enter);
    app.focus(DetailBox::Transport);
    let terminal = drawn(&mut app, 220, 120);
    assert_eq!(corner_color(&terminal, "Transport"), accent);
    assert_eq!(corner_color(&terminal, "Water"), dim);
    assert_eq!(corner_color(&terminal, "Map"), dim);
    // A click on a box focuses it.
    let box_at = app
        .mouse
        .layout
        .boxes
        .iter()
        .find(|(target, _)| *target == DetailBox::Forecast)
        .map(|(_, rect)| *rect)
        .unwrap();
    app.mouse(crossterm::event::MouseEvent {
        kind: crossterm::event::MouseEventKind::Down(crossterm::event::MouseButton::Left),
        column: box_at.x + 2,
        row: box_at.y + 1,
        modifiers: crossterm::event::KeyModifiers::NONE,
    });
    assert_eq!(app.focused_box(), Some(DetailBox::Forecast));
}

#[test]
fn the_transport_the_links_and_the_packing_list_show_their_summary() {
    let mut app = on_ridge();
    app.zone = TimeZone::UTC;
    let text = screen(&drawn(&mut app, 220, 120));
    assert!(text.contains("No transport"), "{text}");
    assert!(text.contains("No packing list"), "{text}");
    app.transports = vec![ridge_transport(true)];
    app.lists = vec![PackingList {
        id: ListId(1),
        name: "Invented Ridge Kit".to_owned(),
        base: Grams::new(4200),
        template: false,
    }];
    let index = app.order[app.cursor];
    app.adventures[index].list_id = Some(ListId(1));
    let text = screen(&drawn(&mut app, 220, 120));
    assert!(
        text.contains("⇒  Mon 18 May 06:12  Ashford Hbf → Fernhill · direct"),
        "{text}"
    );
    assert!(
        text.contains("⇐  Wed 20 May 15:00  Fernhill → Ashford Hbf · direct"),
        "{text}"
    );
    assert!(text.contains("Invented Ridge Kit · base 4200 g"), "{text}");
    assert!(text.contains("https://example.org/tour"), "{text}");
    assert!(
        !text.contains("Tour  "),
        "a link shows only its URL: {text}"
    );
    app.transports = vec![ridge_transport(false)];
    let text = screen(&drawn(&mut app, 220, 120));
    assert!(text.contains("⇐  none"), "{text}");
}

#[test]
fn the_forecast_box_shows_the_state_of_the_forecast() {
    let mut app = on_ridge();
    let index = app.order[app.cursor];
    app.adventures[index].start_date = None;
    app.adventures[index].end_date = None;
    let text = screen(&drawn(&mut app, 220, 120));
    assert!(text.contains("No dates"), "{text}");
    let day = jiff::civil::date(2026, 11, 20);
    app.adventures[index].start_date = Some(day);
    app.adventures[index].end_date = Some(day);
    let id = app.adventures[index].id;
    let stamp = crate::meteo::route::Stamp::of(&app.adventures[index], app.today()).unwrap();
    app.forecast_fetched(
        id,
        stamp,
        Err("HTTP status 500".to_owned()),
        std::time::Instant::now(),
    );
    let text = screen(&drawn(&mut app, 220, 120));
    assert!(text.contains("No forecast: HTTP status 500"), "{text}");
    app.forecast_fetched(
        id,
        stamp,
        Ok(crate::tui::weather::app::tests::forecast(4)),
        std::time::Instant::now(),
    );
    let text = screen(&drawn(&mut app, 220, 120));
    assert!(text.contains("Fri 20 Nov  Slight rain showers"), "{text}");
    assert!(!text.contains("No forecast"), "{text}");
    // The sun times take the zone of the forecast, but not of a forecast for other days or for
    // another start: until the new fetch comes, they take the zone of the app.
    app.zone = TimeZone::UTC;
    assert_eq!(app.sun_zone(id), TimeZone::get("Europe/Berlin").unwrap());
    app.adventures[index].end_date = day.tomorrow().ok();
    assert_eq!(app.sun_zone(id), TimeZone::UTC);
}

#[test]
fn without_pictures_the_column_ends_with_the_last_box_and_no_credit() {
    let mut app = areas::with_areas();
    app.detail_scroll = usize::MAX;
    let rows = rows(&drawn(&mut app, 100, 40));
    let text = rows.join("\n");
    // The full credits stand in the data sources of the help, and the braille map has no tiles.
    assert!(!text.contains("Bundesamt"), "{text}");
    assert!(!text.contains("? sources"), "{text}");
    let last = rows
        .iter()
        .rposition(|row| row.contains("╰─"))
        .unwrap_or_else(|| panic!("{text}"));
    let notes = titles(&rows)
        .into_iter()
        .find(|(_, title)| *title == "Post-trip notes")
        .unwrap()
        .0;
    assert!(notes < last, "{text}");
}

#[test]
fn a_long_way_wraps_its_stops_in_a_box_of_the_narrowest_grid() {
    let mut app = on_ridge();
    app.zone = TimeZone::UTC;
    let mut transport = ridge_transport(false);
    let ride = &mut transport.there.itinerary.legs[0];
    "Invented Central Station".clone_into(&mut ride.from.name);
    "Invented-Valley-Upper-Village".clone_into(&mut ride.to.name);
    app.transports = vec![transport];
    // Without the list, the details box of 90 columns holds a pane of 88 cells: two columns of
    // 44 cells, the narrowest grid.
    app.apply(Action::ToggleList);
    let rows = rows(&drawn(&mut app, 90, 140));
    assert!(app.detail_grid, "{rows:#?}");
    let text = rows.join("\n");
    assert!(text.contains("⇒  Mon 18 May 06:12 · direct"), "{text}");
    assert!(text.contains("   Invented Central Station →"), "{text}");
    assert!(text.contains("   Invented-Valley-Upper-Village"), "{text}");
    let cut = rows
        .iter()
        .any(|row| row.contains("Invented") && row.contains('…'));
    assert!(!cut, "the box cuts no stop: {text}");
}

#[test]
fn a_click_on_a_box_in_view_keeps_the_scroll() {
    let mut app = on_ridge();
    app.apply(Action::Enter);
    drawn(&mut app, 100, 34);
    app.detail_scroll = 10;
    drawn(&mut app, 100, 34);
    let (target, rect) = *app.mouse.layout.boxes.last().unwrap();
    app.mouse(crossterm::event::MouseEvent {
        kind: crossterm::event::MouseEventKind::Down(crossterm::event::MouseButton::Left),
        column: rect.x + 2,
        row: rect.y,
        modifiers: crossterm::event::KeyModifiers::NONE,
    });
    drawn(&mut app, 100, 34);
    assert_eq!(app.focused_box(), Some(target));
    assert_eq!(app.detail_scroll, 10);
}

#[test]
fn a_scrolled_column_shows_the_same_rows_with_the_boxes_cut_at_the_top() {
    let mut app = on_ridge();
    app.adventures[0].notes = vec!["Note line"; 40].join("\n");
    app.apply(Action::ToggleList);
    let top = rows(&drawn(&mut app, 100, 60));
    let (map_top, map_bottom) = box_rows(&top, "Map").unwrap();
    // Two rows into the box below the map, so that box loses its top border and its first line.
    let scroll = map_bottom - map_top + 3;
    app.detail_scroll = scroll;
    let scrolled = rows(&drawn(&mut app, 100, 60));
    assert_eq!(
        app.detail_scroll, scroll,
        "the column is longer than the pane"
    );
    assert!(!scrolled[map_top].contains('╭'), "{scrolled:#?}");
    // Down to the last row of the pane, where the unscrolled column cuts a box at the bottom.
    let last = top.iter().rposition(|row| row.contains("╰─")).unwrap();
    for row in map_top..last - scroll {
        assert_eq!(scrolled[row], top[row + scroll], "row {row}");
    }
}
