//! The moves in the place pane, the scroll of the bands and the focus.

use super::*;

/// An app as after a draw of `total` days in bands of `band_days` days.
fn weather_app(total: usize, band_days: usize) -> App {
    let mut app = app_with_forecasts();
    app.pane = Pane::Weather;
    app.bands_drawn(total, band_days);
    app
}

#[test]
fn j_and_k_move_through_the_places_and_stop_at_the_ends() {
    let mut app = App::new(places(), Layout::Maximal);
    app.apply(Action::Up);
    assert_eq!(app.place_cursor, 0);
    for expected in [1, 2, 3, 3] {
        app.apply(Action::Down);
        assert_eq!(app.place_cursor, expected);
    }
    app.apply(Action::First);
    assert_eq!(app.place_cursor, 0);
    app.apply(Action::Last);
    assert_eq!(app.place_cursor, 3);
}

#[test]
fn half_a_page_moves_half_the_visible_places() {
    let mut app = App::new(places(), Layout::Maximal);
    app.place_rows = 4;
    app.apply(Action::HalfPageDown);
    assert_eq!(app.place_cursor, 2);
    app.apply(Action::HalfPageDown);
    assert_eq!(app.place_cursor, 3);
    app.apply(Action::HalfPageUp);
    assert_eq!(app.place_cursor, 1);
}

#[test]
fn a_new_place_shows_its_forecast_from_today() {
    let mut app = weather_app(12, 3);
    app.apply(Action::Down);
    assert_eq!(app.band(), 1);
    app.pane = Pane::Places;
    app.apply(Action::Down);
    assert_eq!(app.band(), 0);
}

#[test]
fn the_focus_moves_with_l_enter_h_and_esc() {
    let mut app = App::new(places(), Layout::Maximal);
    app.apply(Action::Right);
    assert_eq!(app.pane, Pane::Weather);
    app.apply(Action::Left);
    assert_eq!(app.pane, Pane::Places);
    app.apply(Action::Left);
    assert_eq!(app.pane, Pane::Places, "h in the place pane does nothing");
    app.apply(Action::Enter);
    assert_eq!(app.pane, Pane::Weather);
    app.apply(Action::Enter);
    assert_eq!(
        app.pane,
        Pane::Weather,
        "Enter in the weather pane does nothing"
    );
    assert_eq!(app.apply(Action::Back), None);
    assert_eq!(app.pane, Pane::Places);
    assert_eq!(app.apply(Action::Back), Some(Command::Quit));
    assert_eq!(app.apply(Action::Quit), Some(Command::Quit));
}

#[test]
fn j_and_k_scroll_one_band_of_3_days() {
    let mut app = weather_app(12, 3);
    app.apply(Action::Up);
    assert_eq!((app.band(), app.band_range()), (0, 0..3));
    for _ in 0..20 {
        app.apply(Action::Down);
    }
    assert_eq!(app.band(), 3, "the last band shows day 10 to day 12");
    assert_eq!(app.band_range(), 9..12);
    app.apply(Action::Up);
    assert_eq!(app.band_range(), 6..9);
    app.apply(Action::First);
    assert_eq!(app.band(), 0);
    app.apply(Action::Last);
    assert_eq!(app.band(), 3);
}

#[test]
fn half_a_page_scrolls_one_band_too() {
    let mut app = weather_app(12, 3);
    app.apply(Action::HalfPageDown);
    assert_eq!(app.band_range(), 3..6);
    app.apply(Action::HalfPageUp);
    assert_eq!(app.band_range(), 0..3);
}

#[test]
fn the_last_band_can_hold_fewer_days() {
    let mut app = weather_app(10, 3);
    app.apply(Action::Last);
    assert_eq!(app.band_range(), 9..10);
    let mut narrow = weather_app(12, 1);
    narrow.apply(Action::Last);
    assert_eq!(
        narrow.band(),
        11,
        "a narrow pane shows one day in each band"
    );
}

#[test]
fn twelve_days_make_4_bands_of_3_and_more_bands_of_fewer_days() {
    for (band_days, bands) in [(3, 4), (2, 6), (1, 12)] {
        let mut app = weather_app(12, band_days);
        app.apply(Action::Last);
        assert_eq!(app.band() + 1, bands, "{band_days} days in each band");
        assert_eq!(app.band_range().end, 12);
    }
}

#[test]
fn a_new_width_keeps_the_first_day_in_view() {
    let mut app = weather_app(12, 3);
    app.apply(Action::Down);
    assert_eq!(app.band_range(), 3..6);
    app.bands_drawn(12, 1);
    assert_eq!(app.band_range(), 3..4, "day 4 stays");
    app.bands_drawn(12, 3);
    assert_eq!(app.band_range(), 3..6);
    let mut narrow = weather_app(12, 1);
    for _ in 0..4 {
        narrow.apply(Action::Down);
    }
    narrow.bands_drawn(12, 3);
    assert_eq!(narrow.band_range(), 3..6, "the band of day 5");
    narrow.bands_drawn(5, 3);
    assert_eq!(narrow.band_range(), 3..5, "a shorter forecast moves back");
}

#[test]
fn a_short_forecast_does_not_scroll() {
    let mut app = weather_app(2, 3);
    app.apply(Action::Down);
    app.apply(Action::Last);
    assert_eq!((app.band(), app.band_range()), (0, 0..2));
    let mut empty = weather_app(0, 3);
    empty.apply(Action::Down);
    assert_eq!(empty.band(), 0);
    assert!(empty.band_range().is_empty());
}

#[test]
fn a_draw_with_wider_bands_moves_the_band_back() {
    let mut app = weather_app(12, 1);
    app.apply(Action::Last);
    app.bands_drawn(12, 3);
    assert_eq!(app.band(), 3);
    app.bands_drawn(12, 0);
    assert_eq!(app.band_days, 1, "a band has one day at least");
}

#[test]
fn b_toggles_the_layout_and_the_help_takes_the_next_key() {
    let mut app = App::new(places(), Layout::Maximal);
    app.apply(Action::ToggleLayout);
    assert_eq!(app.panes.layout(), Layout::Minimal);
    app.apply(Action::Help);
    assert_eq!(app.mode(), Mode::Help);
    assert!(app.waits_for_a_key());
    assert_eq!(
        app.apply(Action::Quit),
        None,
        "the key closes the help only"
    );
    assert_eq!(app.mode(), Mode::Normal);
}

#[test]
fn o_o_opens_the_map_in_the_place_pane_and_the_forecast_in_the_weather_pane() {
    let mut app = App::new(places(), Layout::Maximal);
    assert_eq!(
        app.apply(Action::OpenInBrowser),
        Some(Command::Browse(
            "https://www.openstreetmap.org/?mlat=51.3396&mlon=12.3713#map=12/51.3396/12.3713"
                .to_owned()
        ))
    );
    app.pane = Pane::Weather;
    assert_eq!(
        app.apply(Action::OpenInBrowser),
        Some(Command::Browse(
            "https://open-meteo.com/en/docs?latitude=51.3396&longitude=12.3713&timezone=auto"
                .to_owned()
        ))
    );
    let mut empty = App::new(Vec::new(), Layout::Maximal);
    assert_eq!(empty.apply(Action::OpenInBrowser), None);
}

#[test]
fn the_scroll_keeps_the_cursor_below_the_starred_places_in_view() {
    let mut app = App::new(places(), Layout::Maximal);
    app.place_rows = 1;
    app.select_place(3);
    assert_eq!(app.place_scroll, 2, "the third place below the starred");
    app.select_place(0);
    assert_eq!(app.place_scroll, 2, "a starred needs no scroll");
    app.select_place(1);
    assert_eq!(app.place_scroll, 0);
    app.place_list = PlaceList::Compact;
    app.select_place(3);
    assert_eq!(app.place_scroll, 3, "a compact list counts the starred too");
}

#[test]
fn ctrl_b_hides_the_places_in_minimal_and_a_move_to_them_shows_them_again() {
    let mut app = App::new(places(), Layout::Maximal);
    app.apply(Action::ToggleList);
    assert!(!app.panes.list_shown());
    assert_eq!(app.panes.layout(), Layout::Minimal);
    assert_eq!(app.pane, Pane::Weather, "the weather takes the focus");
    app.apply(Action::ToggleList);
    assert!(app.panes.list_shown());
    assert_eq!(app.panes.layout(), Layout::Maximal);
    assert_eq!(app.pane, Pane::Weather);

    app.apply(Action::ToggleList);
    app.apply(Action::Left);
    assert_eq!(app.pane, Pane::Places);
    assert!(app.panes.list_shown(), "h shows the places again");
    assert_eq!(app.panes.layout(), Layout::Maximal);
}
