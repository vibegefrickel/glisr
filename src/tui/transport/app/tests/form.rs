//! The search at the top: `s`, the keys of its fields, the completion of the Weather places and
//! each kind of place text.

use super::*;
use crate::tui::transport::keys::Action;

#[test]
fn s_gives_the_search_the_keys_and_tab_changes_the_field() {
    let mut app = app();
    app.select_trip(TripId(3));
    app.pane = Pane::Detail;
    app.apply(Action::EditSearch);
    assert!(app.on_search());
    assert_eq!(app.pane, Pane::List);
    assert_eq!(app.mode(), Mode::Edit);
    assert_eq!(app.form.field, Field::From);
    app.search_key(&key(KeyCode::Tab));
    assert_eq!(app.form.field, Field::To);
    app.search_key(&key(KeyCode::Tab));
    assert_eq!(app.form.field, Field::When);
    app.search_key(&key(KeyCode::Tab));
    assert_eq!(app.form.field, Field::From);
    app.search_key(&key(KeyCode::BackTab));
    assert_eq!(app.form.field, Field::When);
    app.search_key(&key(KeyCode::BackTab));
    assert_eq!(app.form.field, Field::To);
    app.search_key(&key(KeyCode::BackTab));
    assert_eq!(app.form.field, Field::From);
}

#[test]
fn enter_on_the_search_gives_it_the_keys_and_esc_leaves_it_with_its_texts() {
    let mut app = app();
    app.apply(Action::Enter);
    assert_eq!(app.overlay, Some(Overlay::Search));
    type_in(&mut app, "Brook");
    app.search_key(&key(KeyCode::Up));
    assert_eq!(app.search_key(&key(KeyCode::Esc)), None);
    assert_eq!(app.overlay, None);
    assert_eq!(app.form.from.text(), "Brook");
}

#[test]
fn the_completion_takes_the_starred_place_first_and_right_takes_it_at_the_end() {
    let mut app = app();
    let mut starred = brookmere();
    starred.name = Some("Ashby".to_owned());
    starred.starred = true;
    app.places = vec![home(), brookmere(), starred];
    app.apply(Action::EditSearch);
    assert_eq!(app.completion(Field::From), None);
    type_in(&mut app, "as");
    assert_eq!(app.completion(Field::From).as_deref(), Some("hford"));
    app.places.swap(0, 2);
    assert_eq!(app.completion(Field::From).as_deref(), Some("hby"));
    app.search_key(&key(KeyCode::Left));
    app.search_key(&key(KeyCode::Right));
    assert_eq!(app.form.from.text(), "as");
    app.search_key(&key(KeyCode::Right));
    assert_eq!(app.form.from.text(), "ashby");
    assert_eq!(app.completion(Field::From), None);
    assert_eq!(app.completion(Field::When), None);
    app.form.field = Field::When;
    app.search_key(&key(KeyCode::Right));
    assert_eq!(app.form.when.text(), "");
}

#[test]
fn a_place_reads_as_coordinates_a_weather_place_a_known_point_or_a_name_to_look_up() {
    let mut app = app();
    fill(&mut app, "51.3, 12.3", "brookmere", "");
    assert_eq!(
        app.place_point(Field::From),
        Ok(Some(Coordinate {
            latitude: 51.3,
            longitude: 12.3
        }))
    );
    assert_eq!(
        app.place_point(Field::To),
        Ok(Some(Coordinate {
            latitude: 50.5,
            longitude: 11.5
        }))
    );
    app.form.to.field = TextField::from("Ashford, Example County");
    assert_eq!(app.place_point(Field::To).unwrap().unwrap().latitude, 51.34);
    app.form.to.field = TextField::from("Fernhill");
    assert_eq!(app.place_point(Field::To), Ok(None));
    let point = Coordinate {
        latitude: 49.0,
        longitude: 9.0,
    };
    app.form.to = PlaceField::known("Fernhill", point);
    assert_eq!(app.place_point(Field::To), Ok(Some(point)));
    app.form.to.field.insert('s');
    assert_eq!(app.place_point(Field::To), Ok(None));
    assert_eq!(app.place_point(Field::When), Ok(None));
}

#[test]
fn an_empty_place_and_bad_coordinates_are_errors() {
    let mut app = app();
    let error = app.place_point(Field::From).unwrap_err();
    assert!(error.contains("type the place of from"), "{error}");
    app.form.to.field = TextField::from("91, 12");
    let error = app.place_point(Field::To).unwrap_err();
    assert!(error.contains("latitude"), "{error}");
}

#[test]
fn plus_and_minus_in_when_move_the_day_and_keep_the_time() {
    let mut app = app();
    app.apply(Action::EditSearch);
    app.form.field = Field::When;
    app.form.when = "a 31.5.2026 18:00".into();
    app.search_key(&key(KeyCode::Char('+')));
    assert_eq!(app.form.when.text(), "a 1.6.2026 18:00");
    app.search_key(&key(KeyCode::Char('-')));
    app.search_key(&key(KeyCode::Char('-')));
    assert_eq!(app.form.when.text(), "a 30.5.2026 18:00");
    // A time without a day moves from today, 10 May.
    app.form.when = "d 7:00".into();
    app.search_key(&key(KeyCode::Char('+')));
    assert_eq!(app.form.when.text(), "d 11.5.2026 7:00");
    app.form.when = "later".into();
    app.search_key(&key(KeyCode::Char('+')));
    assert!(app.status.error.as_ref().unwrap().contains("is no time"));
    assert_eq!(app.form.when.text(), "later");
    // In a place field, `-` is a character of the name.
    app.form.field = Field::From;
    app.form.from.field = "Halle".into();
    app.search_key(&key(KeyCode::Char('-')));
    assert_eq!(app.form.from.text(), "Halle-");
}
