//! The search form and the bar: the start, the line, the read moment, a running search, the
//! question, the pickers and the help.

use super::*;

#[test]
fn the_search_shows_the_start_the_line_and_the_read_moment_under_it() {
    let mut app = app();
    app.apply(Action::EditSearch);
    app.form.line = "Bern tomorrow around 11".into();
    let text = screen(&mut app, 30);
    // The rows join without a break, so the order of the texts is the order of the rows.
    let position = |needle: &str| text.find(needle).unwrap_or_else(|| panic!("{text}"));
    let start = position("from home, Ashford");
    let line = position("to   Bern tomorrow around 11");
    let reading = position("     Mon 11 May, departs from 10:30");
    assert!(start < line && line < reading, "{text}");
    app.form.from = "Example Village".into();
    app.form.start = Some(KnownPlace {
        text: "Example Village".to_owned(),
        point: Coordinate {
            latitude: 50.0,
            longitude: 10.0,
        },
    });
    app.form.line = "Bern 31.2.".into();
    let text = screen(&mut app, 30);
    assert!(text.contains("from Example Village"), "{text}");
    assert!(text.contains("is not a valid date"), "{text}");
    app.form.from = TextField::default();
    app.form.start = None;
    app.places.retain(|place| !place.starred);
    let text = screen(&mut app, 30);
    assert!(
        text.contains("from star a place in the Weather tab"),
        "{text}"
    );
}

#[test]
fn a_running_search_shows_in_the_bar_and_a_note_shows_on_the_right() {
    let mut app = app();
    let text = screen(&mut app, 30);
    assert!(text.contains("s gives the search the keys"), "{text}");
    assert!(text.contains("s enter search · j k transports"), "{text}");
    app.searching = Some(list_search());
    let text = screen(&mut app, 30);
    assert!(text.contains("searching…"), "{text}");
    assert!(text.contains("Transitous searches the trips…"), "{text}");
    app.status.error = Some("the search failed: no network".to_owned());
    let text = screen(&mut app, 30);
    assert!(text.contains("the search failed: no network"), "{text}");
    app.status.error = None;
    app.status.text = "saved the transport".to_owned();
    let text = screen(&mut app, 30);
    assert!(text.contains("saved the transport"), "{text}");
}

#[test]
fn the_bar_shows_the_tabs_the_adventure_and_the_attribution() {
    let mut app = app();
    app.select_transport(TransportId(1));
    let text = screen(&mut app, 30);
    assert!(text.contains(&crate::tui::tabs::group_text()), "{text}");
    assert!(text.contains(SOURCES), "{text}");
    assert!(text.contains("Ridge Trail"), "{text}");
}

#[test]
fn the_question_the_pickers_and_the_help_draw() {
    let mut app = app();
    app.select_transport(TransportId(3));
    app.apply(Action::Remove);
    let text = screen(&mut app, 30);
    assert!(
        text.contains("Remove the transport Ashford → Stop 3 on Mon 1 Jun 08:00?"),
        "{text}"
    );
    app.overlay = None;
    app.apply(Action::Attach);
    let text = screen(&mut app, 30);
    assert!(text.contains(ADVENTURE_PICKER_TITLE), "{text}");
    assert!(text.contains("14 Jun 2026"), "{text}");
    app.overlay = None;
    app.ready = Some(crate::tui::transport::app::PlacePicker {
        field: Field::To,
        stops: false,
        hits: vec![Hit {
            name: "Fernhill".to_owned(),
            region: None,
            country: Some("Germany".to_owned()),
            country_code: None,
            latitude: 50.2,
            longitude: 11.0,
            timezone: None,
        }],
        filter: TextField::default(),
        cursor: 0,
    });
    app.open_ready();
    let text = screen(&mut app, 30);
    assert!(text.contains(PLACE_PICKER_TITLE), "{text}");
    assert!(text.contains("Fernhill, Germany"), "{text}");
    app.overlay = None;
    app.apply(Action::Help);
    let text = screen(&mut app, 30);
    assert!(text.contains("Transport keys"), "{text}");
    app.overlay = Some(Overlay::Commands);
    let text = screen(&mut app, 30);
    assert!(text.contains("delete"), "{text}");
}
