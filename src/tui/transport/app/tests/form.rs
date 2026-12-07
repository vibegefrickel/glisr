//! The search at the top: `s`, the keys of the line, the completion of the Weather places, the
//! day keys, the start and each kind of destination.

use super::*;
use crate::tui::transport::keys::Action;

#[test]
fn s_gives_the_line_the_keys() {
    let mut app = app();
    app.select_transport(TransportId(3));
    app.pane = Pane::Detail;
    app.apply(Action::EditSearch);
    assert!(app.on_search());
    assert_eq!(app.pane, Pane::List);
    assert_eq!(app.mode(), Mode::Edit);
    type_in(&mut app, "Brook");
    app.search_key(&key(KeyCode::Tab));
    assert_eq!(app.form.line.text(), "Brook");
}

#[test]
fn enter_on_the_search_gives_it_the_keys_and_esc_leaves_it_with_its_line() {
    let mut app = app();
    app.apply(Action::Enter);
    assert_eq!(app.overlay, Some(Overlay::Search));
    type_in(&mut app, "Garmisch-Partenkirchen");
    assert_eq!(app.search_key(&key(KeyCode::Esc)), None);
    assert_eq!(app.overlay, None);
    assert_eq!(app.form.line.text(), "Garmisch-Partenkirchen");
}

#[test]
fn the_completion_takes_the_starred_place_first_and_right_takes_it_at_the_end() {
    let mut app = app();
    let mut starred = brookmere();
    starred.name = Some("Ashby".to_owned());
    starred.starred = true;
    app.places = vec![home(), brookmere(), starred];
    app.apply(Action::EditSearch);
    assert_eq!(app.completion(), None);
    type_in(&mut app, "as");
    assert_eq!(app.completion().as_deref(), Some("hford"));
    app.places.swap(0, 2);
    assert_eq!(app.completion().as_deref(), Some("hby"));
    app.search_key(&key(KeyCode::Left));
    app.search_key(&key(KeyCode::Right));
    assert_eq!(app.form.line.text(), "as");
    app.search_key(&key(KeyCode::Right));
    assert_eq!(app.form.line.text(), "ashby");
    assert_eq!(app.completion(), None);
}

#[test]
fn a_line_with_a_time_or_a_date_completes_nothing() {
    let mut app = app();
    app.apply(Action::EditSearch);
    for line in ["tomorrow as", "9 as", "31.2. as"] {
        type_in(&mut app, line);
        assert_eq!(app.completion(), None, "{line}");
    }
}

#[test]
fn a_destination_reads_as_coordinates_a_weather_place_a_known_point_or_a_name_to_look_up() {
    let mut app = app();
    assert_eq!(
        app.destination_point("51.3, 12.3"),
        Ok(Some(Coordinate {
            latitude: 51.3,
            longitude: 12.3
        }))
    );
    assert_eq!(
        app.destination_point("brookmere"),
        Ok(Some(Coordinate {
            latitude: 50.5,
            longitude: 11.5
        }))
    );
    let home = app.destination_point("Ashford, Example County");
    assert_eq!(home.unwrap().unwrap().latitude, 51.34);
    assert_eq!(app.destination_point("Fernhill"), Ok(None));
    let point = Coordinate {
        latitude: 49.0,
        longitude: 9.0,
    };
    app.form.known = Some(KnownPlace {
        text: "Fern  hill".to_owned(),
        point,
    });
    assert_eq!(app.destination_point("Fern hill"), Ok(Some(point)));
    assert_eq!(app.destination_point("Fern hills"), Ok(None));
}

#[test]
fn an_empty_destination_and_bad_coordinates_are_errors() {
    let app = app();
    let error = app.destination_point("").unwrap_err();
    assert!(error.contains("type the destination"), "{error}");
    let error = app.destination_point("91, 12").unwrap_err();
    assert!(error.contains("latitude"), "{error}");
}

#[test]
fn up_and_down_move_the_day_and_keep_the_time() {
    let mut app = app();
    app.apply(Action::EditSearch);
    app.form.line = "Fernhill 31.5. by 18".into();
    app.search_key(&key(KeyCode::Up));
    assert_eq!(app.form.line.text(), "Fernhill 1.6. by 18");
    app.search_key(&key(KeyCode::Down));
    app.search_key(&key(KeyCode::Down));
    assert_eq!(app.form.line.text(), "Fernhill 30.5. by 18");
    // A line without a date moves from the day that it means: 9:00 is past, so tomorrow.
    app.form.line = "Fernhill at 9".into();
    app.search_key(&key(KeyCode::Up));
    assert_eq!(app.form.line.text(), "Fernhill on tuesday at 9");
    app.form.line = "Fernhill".into();
    app.search_key(&key(KeyCode::Up));
    assert_eq!(app.form.line.text(), "Fernhill tomorrow");
    app.form.line = "Fernhill 31.2.".into();
    app.search_key(&key(KeyCode::Up));
    assert!(app.status.error.as_ref().unwrap().contains("31.2."));
    assert_eq!(app.form.line.text(), "Fernhill 31.2.");
}

#[test]
fn up_moves_the_field_with_the_date_of_one_moment_and_keeps_the_search_valid() {
    let mut app = app();
    app.apply(Action::EditSearch);
    app.form.from = "Ashford at 13".into();
    app.form.line = "Fernhill tomorrow".into();
    app.search_key(&key(KeyCode::Up));
    assert_eq!(app.status.error, None);
    assert_eq!(app.form.from.text(), "Ashford at 13");
    let (_, moment, back) = app.read_line().unwrap();
    assert_eq!(moment.time, at("2026-05-12T13:00:00Z"));
    assert_eq!(back, None);
}

#[test]
fn up_moves_both_ways_of_a_search_there_and_back() {
    let mut app = app();
    app.apply(Action::EditSearch);
    app.form.from = "Ashford tomorrow at 9".into();
    app.form.line = "Fernhill tomorrow by 18".into();
    app.search_key(&key(KeyCode::Up));
    assert_eq!(app.status.error, None);
    let (_, moment, back) = app.read_line().unwrap();
    assert_eq!(moment.time, at("2026-05-12T09:00:00Z"));
    assert_eq!(back.unwrap().1.time, at("2026-05-12T18:00:00Z"));
}

#[test]
fn the_start_is_home_and_without_home_an_error_names_the_weather_tab() {
    let mut app = app();
    assert_eq!(app.start().unwrap().unwrap().text, "Ashford");
    app.places = vec![brookmere()];
    let error = app.start().unwrap_err();
    assert!(error.contains("star a place in the Weather tab"), "{error}");
}
