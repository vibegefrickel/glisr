//! Enter in the search: the read of the time, a free search, a place name through the place
//! search, one hit, several hits with the picker, no hit and an error.

use super::*;
use crate::model::Coordinate;

fn hit(name: &str, latitude: f64) -> Hit {
    Hit {
        name: name.to_owned(),
        region: Some("Example Region".to_owned()),
        country: Some("Germany".to_owned()),
        country_code: Some("DE".to_owned()),
        latitude,
        longitude: 11.0,
        timezone: None,
    }
}

/// Enter in the search.
fn enter(app: &mut App) -> Option<Command> {
    app.overlay = Some(Overlay::Search);
    app.search_key(&key(KeyCode::Enter))
}

#[test]
fn a_free_search_reads_both_places_and_the_time_and_links_nothing() {
    let mut app = app();
    fill(&mut app, "brookmere", "50.6, 10.9", "a 18.5.2026 10:00");
    let search = search_of(enter(&mut app));
    assert_eq!(app.overlay, None);
    assert_eq!(search.origin, "brookmere");
    assert_eq!(search.destination, "50.6, 10.9");
    assert_eq!(
        search.query.from,
        Coordinate {
            latitude: 50.5,
            longitude: 11.5
        }
    );
    assert_eq!(search.query.to.latitude, 50.6);
    assert_eq!(search.query.time, at("2026-05-18T10:00:00Z"));
    assert!(search.query.arrive_by);
    assert_eq!(search.attachment, None);
}

#[test]
fn an_empty_time_departs_now_and_a_time_without_a_date_runs_today() {
    let mut app = app();
    fill(&mut app, "Ashford", "Brookmere", "");
    let search = search_of(enter(&mut app));
    assert_eq!(search.query.time, noon());
    assert!(!search.query.arrive_by);
    app.form.when = TextField::from("d 7:30");
    let search = search_of(enter(&mut app));
    assert_eq!(search.query.time, at("2026-05-10T07:30:00Z"));
}

#[test]
fn a_bad_time_or_an_empty_place_keeps_the_search_open_on_its_field() {
    let mut app = app();
    fill(&mut app, "Ashford", "Brookmere", "d 25:00");
    app.form.field = Field::From;
    assert_eq!(enter(&mut app), None);
    assert_eq!(app.overlay, Some(Overlay::Search));
    assert_eq!(app.form.field, Field::When);
    assert!(app.status.error.as_ref().unwrap().contains("is no time"));
    app.form.when = TextField::default();
    app.form.to.field = TextField::default();
    assert_eq!(enter(&mut app), None);
    assert_eq!(app.form.field, Field::To);
    assert!(
        app.status
            .error
            .as_ref()
            .unwrap()
            .contains("type the place of to")
    );
}

#[test]
fn a_running_search_or_lookup_makes_enter_wait() {
    let mut app = app();
    fill(&mut app, "Ashford", "Brookmere", "");
    app.searching = Some(list_search());
    assert_eq!(enter(&mut app), None);
    assert!(app.status.error.as_ref().unwrap().contains("a search runs"));
    app.searching = None;
    app.lookup = Some(Lookup {
        field: Field::To,
        query: "Fernhill".to_owned(),
    });
    assert_eq!(enter(&mut app), None);
}

#[test]
fn a_place_name_asks_the_place_search_and_one_hit_goes_on_with_the_search() {
    let mut app = app();
    fill(&mut app, "Fernhill", "Brookmere", "");
    assert_eq!(
        enter(&mut app),
        Some(Command::FindPlace("Fernhill".to_owned()))
    );
    assert_eq!(
        app.lookup,
        Some(Lookup {
            field: Field::From,
            query: "Fernhill".to_owned()
        })
    );
    assert_eq!(app.places_found("Elsewhere", Ok(Vec::new())), None);
    assert!(app.lookup.is_some());
    let search = search_of(app.places_found("Fernhill", Ok(vec![hit("Fernhill", 50.2)])));
    assert_eq!(app.lookup, None);
    assert_eq!(search.origin, "Fernhill");
    assert_eq!(search.query.from.latitude, 50.2);
    // The known point stays with its text, so the next Enter asks no place search.
    assert_eq!(search_of(enter(&mut app)).query.from.latitude, 50.2);
}

#[test]
fn no_hit_or_a_failed_place_search_is_an_error_on_its_field() {
    let mut app = app();
    fill(&mut app, "Ashford", "Nowhere", "");
    assert_eq!(
        enter(&mut app),
        Some(Command::FindPlace("Nowhere".to_owned()))
    );
    app.form.field = Field::From;
    assert_eq!(app.places_found("Nowhere", Ok(Vec::new())), None);
    assert_eq!(app.form.field, Field::To);
    assert_eq!(app.overlay, Some(Overlay::Search));
    app.overlay = None;
    let error = app.status.error.clone().unwrap();
    assert!(error.contains("no place \"Nowhere\""), "{error}");
    assert_eq!(
        enter(&mut app),
        Some(Command::FindPlace("Nowhere".to_owned()))
    );
    assert_eq!(
        app.places_found("Nowhere", Err("no network".to_owned())),
        None
    );
    let error = app.status.error.clone().unwrap();
    assert_eq!(error, "the place search failed: no network");
    assert_eq!(app.overlay, Some(Overlay::Search));
}

#[test]
fn an_error_of_the_place_search_keeps_an_open_help() {
    let mut app = app();
    fill(&mut app, "Ashford", "Nowhere", "");
    enter(&mut app);
    app.overlay = Some(Overlay::Help);
    app.places_found("Nowhere", Ok(Vec::new()));
    assert_eq!(app.overlay, Some(Overlay::Help));
    assert_eq!(app.form.field, Field::To);
}

#[test]
fn several_hits_open_the_picker_and_enter_takes_one() {
    let mut app = app();
    fill(&mut app, "Ashford", "Fernhill", "");
    enter(&mut app);
    let hits = vec![hit("Fernhill", 50.2), hit("Fernhill", 48.1)];
    assert_eq!(app.places_found("Fernhill", Ok(hits)), None);
    assert_eq!(app.mode(), Mode::Pick);
    let picker = app.place_picker().unwrap();
    let choices = App::place_choices(picker);
    assert_eq!(choices.len(), 2);
    assert_eq!(choices[0].label, "Fernhill, Example Region, Germany");
    assert_eq!(choices[1].detail, "48.1000, 11.0000");
    assert_eq!(app.pick_key(&key(KeyCode::Down)), None);
    assert_eq!(app.place_picker().unwrap().cursor, 1);
    let search = search_of(app.pick_key(&key(KeyCode::Enter)));
    assert_eq!(search.query.to.latitude, 48.1);
    assert_eq!(app.overlay, None);
}

#[test]
fn esc_in_the_picker_returns_to_the_field_and_a_filter_without_a_choice_stays() {
    let mut app = app();
    fill(&mut app, "Fernhill", "Brookmere", "");
    enter(&mut app);
    app.places_found(
        "Fernhill",
        Ok(vec![hit("Fernhill", 50.2), hit("Fernhill", 48.1)]),
    );
    for character in "zz".chars() {
        app.pick_key(&key(KeyCode::Char(character)));
    }
    assert_eq!(app.pick_key(&key(KeyCode::Enter)), None);
    assert_eq!(app.mode(), Mode::Pick);
    app.pick_key(&key(KeyCode::Esc));
    assert_eq!(app.overlay, Some(Overlay::Search));
    assert_eq!(app.form.field, Field::From);
    assert_eq!(app.place_picker_key(&key(KeyCode::Enter)), None);
}

#[test]
fn the_hits_wait_while_a_question_is_open() {
    let mut app = app();
    fill(&mut app, "Fernhill", "Brookmere", "");
    enter(&mut app);
    app.overlay = Some(Overlay::Help);
    app.places_found(
        "Fernhill",
        Ok(vec![hit("Fernhill", 50.2), hit("Fernhill", 48.1)]),
    );
    assert_eq!(app.mode(), Mode::Help);
    assert!(app.ready.is_some());
    app.overlay = None;
    app.open_ready();
    assert_eq!(app.mode(), Mode::Pick);
    assert_eq!(app.ready, None);
}
