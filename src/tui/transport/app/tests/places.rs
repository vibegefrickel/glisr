//! Enter in the search: the read of the spoken time, the start at home, a place name through the
//! place search, one hit, several hits with the picker, no hit and an error.

use super::*;

/// Enter in the search.
fn enter(app: &mut App) -> Option<Command> {
    app.overlay = Some(Overlay::Search);
    app.search_key(&key(KeyCode::Enter))
}

/// The app with the Weather place Bern without a star.
fn bern_app() -> App {
    let mut app = app();
    let mut bern = brookmere();
    bern.name = Some("Bern".to_owned());
    bern.latitude = 46.95;
    app.places.push(bern);
    app
}

/// The search of Enter on `line` in the app with Bern.
fn search_bern(line: &str) -> Search {
    let mut app = bern_app();
    fill(&mut app, line);
    search_of(enter(&mut app))
}

#[test]
fn a_free_search_starts_at_home_and_reads_the_destination_and_the_time() {
    let mut app = app();
    fill(&mut app, "50.6, 10.9 18.5.2026 by 10");
    let search = search_of(enter(&mut app));
    assert_eq!(app.overlay, None);
    assert_eq!(search.origin, "Ashford");
    assert_eq!(search.destination, "50.6, 10.9");
    assert_eq!(
        search.query.from,
        Coordinate {
            latitude: 51.34,
            longitude: 12.37
        }
    );
    assert_eq!(search.query.to.latitude, 50.6);
    assert_eq!(search.query.time, at("2026-05-18T10:00:00Z"));
    assert!(search.query.arrive_by);
    assert_eq!(search.way, None);
}

#[test]
fn around_departs_30_minutes_before_the_time() {
    let search = search_bern("Bern tomorrow around 11");
    assert_eq!(search.destination, "Bern");
    assert_eq!(search.query.to.latitude, 46.95);
    assert_eq!(search.query.time, at("2026-05-11T10:30:00Z"));
    assert!(!search.query.arrive_by);
}

#[test]
fn a_line_without_a_time_departs_now() {
    let search = search_bern("Bern");
    assert_eq!(search.query.time, noon());
    assert!(!search.query.arrive_by);
}

#[test]
fn by_arrives_by_the_time_today() {
    let search = search_bern("Bern by 18");
    assert_eq!(search.query.time, at("2026-05-10T18:00:00Z"));
    assert!(search.query.arrive_by);
}

#[test]
fn a_time_more_than_30_minutes_before_the_clock_rolls_over_to_tomorrow() {
    let search = search_bern("Bern 11:29");
    assert_eq!(search.query.time, at("2026-05-11T11:29:00Z"));
    let search = search_bern("Bern 11:30");
    assert_eq!(search.query.time, at("2026-05-10T11:30:00Z"));
    let search = search_bern("Bern tomorrow");
    assert_eq!(search.query.time, at("2026-05-11T07:00:00Z"));
}

#[test]
fn a_parse_error_shows_in_the_dim_row_and_keeps_the_search_open() {
    let mut app = bern_app();
    fill(&mut app, "Bern tomorrow around 11");
    assert_eq!(
        app.reading().as_deref(),
        Ok("Mon 11 May, departs from 10:30")
    );
    type_in(&mut app, "Bern 31.2.");
    let error = app.reading().unwrap_err();
    assert!(error.contains("31.2."), "{error}");
    assert_eq!(enter(&mut app), None);
    assert_eq!(app.overlay, Some(Overlay::Search));
    assert_eq!(app.status.error, Some(error));
    type_in(&mut app, "tomorrow");
    assert_eq!(enter(&mut app), None);
    let error = app.status.error.clone().unwrap();
    assert!(error.contains("type the destination"), "{error}");
}

#[test]
fn a_search_without_home_tells_the_user_to_star_a_place() {
    let mut app = bern_app();
    app.places.retain(|place| !place.starred);
    fill(&mut app, "Bern");
    assert_eq!(enter(&mut app), None);
    assert_eq!(app.overlay, Some(Overlay::Search));
    let error = app.status.error.clone().unwrap();
    assert!(error.contains("star a place in the Weather tab"), "{error}");
}

#[test]
fn a_running_search_or_lookup_makes_enter_wait() {
    let mut app = app();
    fill(&mut app, "Brookmere");
    app.searching = Some(list_search());
    assert_eq!(enter(&mut app), None);
    assert!(app.status.error.as_ref().unwrap().contains("a search runs"));
    app.searching = None;
    app.lookup = Some(Lookup {
        field: Field::To,
        query: "Fernhill".to_owned(),
        stops: false,
    });
    assert_eq!(enter(&mut app), None);
}

#[test]
fn a_destination_name_asks_the_place_search_and_one_hit_goes_on_with_the_search() {
    let mut app = app();
    fill(&mut app, "fernhill tomorrow at 9");
    assert_eq!(
        enter(&mut app),
        Some(Command::FindPlace("fernhill".to_owned()))
    );
    assert_eq!(
        app.lookup,
        Some(Lookup {
            field: Field::To,
            query: "fernhill".to_owned(),
            stops: false,
        })
    );
    assert_eq!(app.places_found("Elsewhere", Ok(Vec::new())), None);
    assert!(app.lookup.is_some());
    let search = search_of(app.places_found("fernhill", Ok(vec![hit("Fernhill", 50.2)])));
    assert_eq!(app.lookup, None);
    assert_eq!(app.form.line.text(), "Fernhill tomorrow at 9");
    assert_eq!(search.destination, "Fernhill");
    assert_eq!(search.query.to.latitude, 50.2);
    assert_eq!(search.query.time, at("2026-05-11T09:00:00Z"));
    // The known point stays with its name, so the next Enter asks no place search.
    assert_eq!(search_of(enter(&mut app)).query.to.latitude, 50.2);
}

#[test]
fn a_hit_whose_name_holds_a_date_shows_the_error_and_starts_no_search() {
    let mut app = app();
    fill(&mut app, "juni street");
    assert_eq!(
        enter(&mut app),
        Some(Command::FindPlace("juni street".to_owned()))
    );
    let name = "Straße des 17. Juni";
    assert_eq!(
        app.places_found("juni street", Ok(vec![hit(name, 52.5)])),
        None
    );
    let error = app.status.error.clone().unwrap_or_default();
    assert!(error.contains("holds a date or a time"), "{error}");
    assert_eq!(app.lookup, None, "no second place search, so no loop");
    assert_eq!(app.overlay, Some(Overlay::Search));
}

#[test]
fn a_start_name_asks_the_place_search_and_its_hit_becomes_the_start() {
    let mut app = app();
    fill(&mut app, "Brookmere tomorrow at 9");
    app.search_key(&key(KeyCode::Tab));
    type_in(&mut app, "fernhill");
    assert_eq!(
        enter(&mut app),
        Some(Command::FindPlace("fernhill".to_owned()))
    );
    assert_eq!(app.lookup.as_ref().unwrap().field, Field::From);
    let search = search_of(app.places_found("fernhill", Ok(vec![hit("Fernhill", 50.2)])));
    assert_eq!(app.form.from.text(), "Fernhill");
    assert_eq!(search.origin, "Fernhill");
    assert_eq!(search.query.from.latitude, 50.2);
    assert_eq!(search.destination, "Brookmere");
    // A Weather place as the start needs no place search. The start keeps the keys.
    type_in(&mut app, "Brookmere");
    assert_eq!(search_of(enter(&mut app)).origin, "Brookmere");
    // `s` gives the keys to the line again.
    app.search_key(&key(KeyCode::Esc));
    app.apply(crate::tui::transport::keys::Action::EditSearch);
    assert_eq!(app.form.focus, Field::To);
}

#[test]
fn no_hit_or_a_failed_place_search_is_an_error() {
    let mut app = app();
    fill(&mut app, "Nowhere");
    assert_eq!(
        enter(&mut app),
        Some(Command::FindPlace("Nowhere".to_owned()))
    );
    assert_eq!(app.places_found("Nowhere", Ok(Vec::new())), None);
    assert_eq!(app.overlay, Some(Overlay::Search));
    app.overlay = None;
    let error = app.status.error.clone().unwrap();
    assert!(error.contains("no place or station \"Nowhere\""), "{error}");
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
    fill(&mut app, "Nowhere");
    enter(&mut app);
    app.overlay = Some(Overlay::Help);
    app.places_found("Nowhere", Ok(Vec::new()));
    assert_eq!(app.overlay, Some(Overlay::Help));
}

#[test]
fn several_hits_open_the_picker_and_enter_takes_one() {
    let mut app = app();
    fill(&mut app, "Fernhill");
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
fn esc_in_the_picker_returns_to_the_line_and_a_filter_without_a_choice_stays() {
    let mut app = app();
    fill(&mut app, "Fernhill");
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
    assert_eq!(app.place_picker_key(&key(KeyCode::Enter)), None);
}

#[test]
fn the_hits_wait_while_a_question_is_open() {
    let mut app = app();
    fill(&mut app, "Fernhill");
    enter(&mut app);
    app.overlay = Some(Overlay::Help);
    app.places_found(
        "Fernhill",
        Ok(vec![hit("Fernhill", 50.2), hit("Fernhill", 48.1)]),
    );
    assert_eq!(app.mode(), Mode::Help);
    assert!(app.ready.is_some());
    app.overlay = None;
    // A `g` of before the picker cannot make the next key of the list a `gr`.
    app.keys.action(key(KeyCode::Char('g')));
    app.open_ready();
    assert_eq!(app.mode(), Mode::Pick);
    assert_eq!(app.ready, None);
    assert_eq!(app.keys.pending(), None);
}

#[test]
fn the_start_can_hold_the_time_and_a_comma_ends_the_name() {
    let mut app = bern_app();
    fill(&mut app, "Bern");
    app.search_key(&key(KeyCode::Tab));
    type_in(&mut app, "Brookmere, tomorrow around 11");
    let search = search_of(enter(&mut app));
    assert_eq!(search.origin, "Brookmere");
    assert_eq!(search.destination, "Bern");
    assert_eq!(search.query.time, at("2026-05-11T10:30:00Z"));
    // `↑` moves the day of the field with the time.
    app.overlay = Some(Overlay::Search);
    app.search_key(&key(KeyCode::Up));
    assert_eq!(app.form.line.text(), "Bern");
    assert!(
        app.form.from.text().ends_with("around 11"),
        "{}",
        app.form.from.text()
    );
    assert_eq!(
        search_of(enter(&mut app)).query.time,
        at("2026-05-12T10:30:00Z")
    );
    // A hit of the place search keeps the time words of the start.
    app.overlay = Some(Overlay::Search);
    type_in(&mut app, "fernhill at 9");
    assert_eq!(
        enter(&mut app),
        Some(Command::FindPlace("fernhill".to_owned()))
    );
    app.places_found("fernhill", Ok(vec![hit("Fernhill", 50.2)]));
    assert_eq!(app.form.from.text(), "Fernhill at 9");
}

#[test]
fn the_example_of_the_maintainer_asks_both_stations_and_searches_there_and_back() {
    let mut app = app();
    fill(&mut app, "Dresden HBF, in 2 days 16:00");
    app.search_key(&key(KeyCode::Tab));
    type_in(&mut app, "Bad Schandau, tomorrow around 13");
    assert_eq!(
        enter(&mut app),
        Some(Command::FindPlace("Bad Schandau".to_owned()))
    );
    assert_eq!(
        app.places_found("Bad Schandau", Ok(vec![hit("Bad Schandau", 50.9)])),
        Some(Command::FindPlace("Dresden HBF".to_owned()))
    );
    let command = app.places_found("Dresden HBF", Ok(vec![hit("Dresden Hauptbahnhof", 51.0)]));
    let search = search_of(command);
    assert_eq!(search.origin, "Bad Schandau");
    assert_eq!(search.destination, "Dresden Hauptbahnhof");
    assert_eq!(search.query.time, at("2026-05-11T12:30:00Z"));
    let back = search.back.unwrap();
    assert_eq!(back.date, Some(jiff::civil::date(2026, 5, 12)));
    assert_eq!(back.time, Some(jiff::civil::time(16, 0, 0, 0)));
    assert!(
        app.status.text.contains(" · back: Tue 12 May"),
        "{}",
        app.status.text
    );
}
