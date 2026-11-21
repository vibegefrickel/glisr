//! The place pane: the two rows of an entry, the starred places with the line under them, the
//! compact list of a short pane, the scroll and the filter.

use super::*;
use crate::{
    model::Place,
    tui::weather::app::{
        PlaceList,
        tests::{place, places, starred},
    },
};

/// The text of the entry rows from the column after the glyph slot.
fn entry_rows(terminal: &Terminal<TestBackend>, app: &App, index: usize) -> (String, String) {
    let (_, rect) = app
        .mouse
        .layout
        .entries
        .iter()
        .find(|(entry, _)| *entry == index)
        .unwrap();
    let text = |y| {
        (rect.x + 3..rect.right())
            .map(|x| cell(terminal, x, y).symbol().to_owned())
            .collect::<String>()
    };
    (text(rect.y), text(rect.y + 1))
}

#[test]
fn an_entry_groups_the_temperatures_and_the_rain_of_today() {
    let mut app = app_in(FrameLayout::Maximal);
    let terminal = drawn(&mut app, 80, 26);
    let (first, second) = entry_rows(&terminal, &app, 0);
    assert_eq!(first, "Leipzig, Saxony    +11°  ▲11 ▼8");
    assert_eq!(second, "51.3396, 12.3713      3.6mm 82%");
}

#[test]
fn a_dry_day_shows_its_rain_sum_without_a_probability() {
    let mut app = app_in(FrameLayout::Maximal);
    let id = app.places[1].id();
    app.forecasts.get_mut(&id).unwrap().days[0].precipitation_sum = 0.0;
    let terminal = drawn(&mut app, 80, 26);
    let (_, second) = entry_rows(&terminal, &app, 0);
    assert_eq!(second, "51.3396, 12.3713          0.0mm");
}

#[test]
fn a_long_title_ends_with_an_ellipsis_and_keeps_the_temperature() {
    let mut app = App::new(
        vec![place(
            "Unterschneidheim-Zöbingen",
            Some("Example Region"),
            48.9,
            10.3,
        )],
        FrameLayout::Maximal,
    );
    app.merge_forecasts(vec![(app.places[0].id(), forecast_of_twelve_days())]);
    let terminal = drawn(&mut app, 80, 26);
    let (first, _) = entry_rows(&terminal, &app, 0);
    assert_eq!(first, "Unterschneidheim-… +11°  ▲11 ▼8");
}

fn forecast_of_twelve_days() -> crate::model::Forecast {
    crate::tui::weather::app::tests::forecast(12)
}

#[test]
fn a_narrow_row_drops_the_coordinates_to_two_decimals() {
    let mut app = app_in(FrameLayout::Minimal);
    let id = app.places[1].id();
    let today = &mut app.forecasts.get_mut(&id).unwrap().days[0];
    today.precipitation_sum = 112.5;
    today.precipitation_probability_max = Some(100);
    today.temperature_min = -12.0;
    today.temperature_max = -10.0;
    let terminal = drawn(&mut app, 60, 26);
    let (first, second) = entry_rows(&terminal, &app, 0);
    assert_eq!(first.trim_end(), "Leipzig, S… +11°  ▲-10 ▼-12");
    assert_eq!(second.trim_end(), "51.34, 12.37   112.5mm 100%");
}

#[test]
fn the_starred_places_stay_on_top_with_a_line_under_them() {
    let mut app = app_in(FrameLayout::Maximal);
    let terminal = drawn(&mut app, 80, 26);
    assert_eq!(app.place_list, PlaceList::Split);
    let line = row_of(&terminal, 3);
    assert!(line.starts_with("├────"), "{line}");
    assert!(line.contains("─┤"), "{line}");
    let mut minimal = app_in(FrameLayout::Minimal);
    let terminal = drawn(&mut minimal, 80, 26);
    assert!(row_of(&terminal, 2).starts_with("──────"));
}

#[test]
fn only_the_places_under_the_line_scroll() {
    let mut list: Vec<Place> = (0..12)
        .map(|index| {
            place(
                &format!("Dorf {index}"),
                None,
                50.0 + f64::from(index),
                10.0,
            )
        })
        .collect();
    list.push(starred("Leipzig", Some("Saxony"), 51.3396, 12.3713));
    let mut app = App::new(list, FrameLayout::Maximal);
    let terminal = drawn(&mut app, 80, 16);
    // 12 inner rows: the starred place, the line and 4 places.
    assert_eq!(app.place_rows, 4);
    assert!(screen(&terminal).contains("Dorf 3"));
    assert!(!screen(&terminal).contains("Dorf 4"));
    app.apply(Action::Last);
    let terminal = drawn(&mut app, 80, 16);
    let text = screen(&terminal);
    assert!(text.contains("Leipzig, Saxony"), "{}", shown(&terminal));
    assert!(text.contains("Dorf 11"), "{}", shown(&terminal));
    assert!(!text.contains("Dorf 7"), "{}", shown(&terminal));
    assert_eq!(app.place_scroll, 8);
    let indices: Vec<usize> = app
        .mouse
        .layout
        .entries
        .iter()
        .map(|(index, _)| *index)
        .collect();
    assert_eq!(indices, [0, 9, 10, 11, 12]);
}

#[test]
fn a_short_pane_or_a_list_without_starred_places_has_no_line() {
    let mut app = app_in(FrameLayout::Maximal);
    let terminal = drawn(&mut app, 80, 9);
    assert_eq!(app.place_list, PlaceList::Compact);
    let pane = app.mouse.layout.places;
    for y in pane.top()..pane.bottom() {
        assert_ne!(cell(&terminal, 0, y).symbol(), "├", "{}", shown(&terminal));
        assert_ne!(
            cell(&terminal, pane.x, y).symbol(),
            "─",
            "{}",
            shown(&terminal)
        );
    }
    let mut plain = App::new(vec![places()[0].clone()], FrameLayout::Maximal);
    let terminal = drawn(&mut plain, 80, 26);
    assert_eq!(plain.place_list, PlaceList::Compact);
    assert!(!row_of(&terminal, 3).starts_with('├'));
}

#[test]
fn many_starred_places_scroll_with_the_others() {
    let list: Vec<Place> = (0..9)
        .map(|index| {
            starred(
                &format!("Dorf {index}"),
                None,
                50.0 + f64::from(index),
                10.0,
            )
        })
        .collect();
    let mut app = App::new(list, FrameLayout::Maximal);
    drawn(&mut app, 80, 20);
    assert_eq!(app.place_list, PlaceList::Compact);
    app.apply(Action::Last);
    let terminal = drawn(&mut app, 80, 20);
    assert!(screen(&terminal).contains("Dorf 8"), "{}", shown(&terminal));
}

#[test]
fn the_filter_shows_its_input_and_the_matching_places() {
    for layout in LAYOUTS {
        for (width, height) in SIZES {
            let mut app = app_in(layout);
            app.apply(Action::Filter);
            for character in "ta".chars() {
                app.filter_key(crossterm::event::KeyEvent::new(
                    crossterm::event::KeyCode::Char(character),
                    crossterm::event::KeyModifiers::NONE,
                ));
            }
            let terminal = drawn(&mut app, width, height);
            let text = screen(&terminal);
            assert!(text.contains("Talheim"), "{}", shown(&terminal));
            assert!(!text.contains("Bergdorf"), "{}", shown(&terminal));
            assert!(row_of(&terminal, height - 1).starts_with(" /ta"));
            let mode = if width < 60 { " F " } else { " FILTER " };
            assert!(row_of(&terminal, height - 2).starts_with(mode));
        }
    }
}

/// The name of the second entry has the dim color when the forecast is older than 3 hours.
fn second_name_is_faint(age_minutes: i64) -> bool {
    let mut app = app_in(FrameLayout::Maximal);
    let fetched_at = now()
        .checked_sub(jiff::SignedDuration::from_mins(age_minutes))
        .unwrap();
    for index in 0..app.places.len() {
        let id = app.places[index].id();
        app.forecasts.get_mut(&id).unwrap().fetched_at = fetched_at;
    }
    let terminal = drawn(&mut app, 80, 26);
    let (_, rect) = app.mouse.layout.entries[1];
    cell(&terminal, rect.x + 3, rect.y).fg == frame::dim().fg.unwrap()
}

#[test]
fn the_name_turns_faint_after_three_hours() {
    assert!(!second_name_is_faint(179));
    assert!(second_name_is_faint(181));
}
