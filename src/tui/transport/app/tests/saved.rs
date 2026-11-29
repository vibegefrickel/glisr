//! The keys on a saved transport: `x`, `A` with the picker and the questions, `od`, `ol`, `gr`
//! and `gp`.

use super::*;
use crate::{
    model::{Grams, ListId},
    transit::booking,
    tui::transport::keys::Action,
};

fn question(app: &App) -> &Question {
    match &app.overlay {
        Some(Overlay::Question(question)) => question,
        other => panic!("no question: {other:?}"),
    }
}

#[test]
fn x_asks_and_y_removes_the_selected_transport() {
    let mut app = app();
    app.apply(Action::Remove);
    assert_eq!(app.overlay, None);
    assert!(app.status.text.contains("Select a saved transport first"));
    app.select_trip(TripId(3));
    app.apply(Action::Remove);
    assert_eq!(
        question(&app).text,
        "Remove the transport Ashford → Stop 3 on Mon 1 Jun 08:00?"
    );
    assert_eq!(question(&app).view().cancel, "keep");
    assert_eq!(
        app.question_key(&key(KeyCode::Char('y'))),
        Some(Command::Remove(TripId(3)))
    );
}

#[test]
fn a_on_a_transport_without_a_link_picks_the_adventure_then_the_direction() {
    let mut app = app();
    app.select_trip(TripId(3));
    assert_eq!(app.apply(Action::Attach), None);
    assert_eq!(app.mode(), Mode::Pick);
    let picker = app.adventure_picker().unwrap();
    let names: Vec<String> = app
        .adventure_choices(picker)
        .into_iter()
        .map(|choice| choice.label)
        .collect();
    assert_eq!(
        names,
        ["Valley Walk", "Lake Loop", "Ridge Trail", "Heath Day"]
    );
    app.pick_key(&key(KeyCode::Enter));
    assert_eq!(
        question(&app).text,
        "Link the transport to \"Valley Walk\" as:"
    );
    assert_eq!(
        question(&app).view().answers,
        [('o', "outbound"), ('r', "return")]
    );
    assert_eq!(
        app.question_key(&key(KeyCode::Char('r'))),
        Some(Command::Attach(TripId(3), link(3, Direction::Return)))
    );
}

#[test]
fn a_taken_direction_asks_before_the_link_replaces_the_old_transport() {
    let mut app = app();
    app.select_trip(TripId(4));
    app.apply(Action::Attach);
    for character in "ridge".chars() {
        app.pick_key(&key(KeyCode::Char(character)));
    }
    app.pick_key(&key(KeyCode::Enter));
    assert_eq!(app.question_key(&key(KeyCode::Char('o'))), None);
    assert!(
        question(&app)
            .text
            .starts_with("\"Ridge Trail\" has the outbound transport")
    );
    assert_eq!(
        app.question_key(&key(KeyCode::Char('y'))),
        Some(Command::Attach(TripId(4), link(1, Direction::Outbound)))
    );
}

#[test]
fn a_on_a_linked_transport_drops_its_link() {
    let mut app = app();
    app.select_trip(TripId(2));
    assert_eq!(app.apply(Action::Attach), Some(Command::Detach(TripId(2))));
}

#[test]
fn a_link_of_the_holder_itself_asks_nothing() {
    let mut app = app();
    assert_eq!(
        app.link_or_ask(Pending::Saved(TripId(1)), link(1, Direction::Outbound)),
        Some(Command::Attach(TripId(1), link(1, Direction::Outbound)))
    );
}

#[test]
fn the_picker_of_a_closes_with_esc_and_stays_without_a_choice() {
    let mut app = app();
    app.select_trip(TripId(3));
    app.apply(Action::Attach);
    app.pick_key(&key(KeyCode::Down));
    assert_eq!(app.adventure_picker().unwrap().cursor, 1);
    app.pick_key(&key(KeyCode::Char('z')));
    app.pick_key(&key(KeyCode::Enter));
    assert_eq!(app.mode(), Mode::Pick);
    app.pick_key(&key(KeyCode::Esc));
    assert_eq!(app.overlay, None);
    assert_eq!(app.question_key(&key(KeyCode::Esc)), None);
    app.adventures.clear();
    app.apply(Action::Attach);
    assert_eq!(app.overlay, None);
    assert!(app.status.text.contains("No adventures yet"));
}

#[test]
fn gr_opens_the_adventure_of_a_linked_transport() {
    let mut app = app();
    app.select_trip(TripId(2));
    assert_eq!(
        app.apply(Action::OpenRoutes),
        Some(Command::Navigate(Navigate::Routes(AdventureId(1))))
    );
    app.select_trip(TripId(3));
    assert_eq!(app.apply(Action::OpenRoutes), None);
    assert!(app.status.text.contains("has no adventure"));
    app.cursor = 0;
    assert_eq!(app.apply(Action::OpenRoutes), None);
}

#[test]
fn gp_opens_the_packing_list_of_the_adventure_of_a_linked_transport() {
    let mut app = app();
    app.select_trip(TripId(1));
    assert_eq!(app.apply(Action::OpenList), None);
    assert!(app.status.text.contains("No packing list"));
    app.adventures[0].list_id = Some(ListId(7));
    app.lists = vec![PackingList {
        id: ListId(7),
        name: "Summer".to_owned(),
        base: Grams::new(4200),
        template: true,
    }];
    assert_eq!(
        app.apply(Action::OpenList),
        Some(Command::Navigate(Navigate::Gear(ListId(7))))
    );
    app.select_trip(TripId(4));
    assert_eq!(app.apply(Action::OpenList), None);
    assert!(app.status.text.contains("has no adventure"));
    app.cursor = 0;
    assert_eq!(app.apply(Action::OpenList), None);
}

#[test]
fn od_opens_bahn_de_with_the_result_or_the_transport_and_ol_opens_l_de() {
    let mut app = app();
    assert_eq!(
        app.apply(Action::OpenBahn),
        Some(Command::Open(booking::BAHN_SEARCH.to_owned()))
    );
    app.results = Some(Results {
        search: list_search(),
        found: vec![found("2026-05-18T09:12:00Z", "2026-05-18T11:00:00Z")],
        cursor: 0,
    });
    let Some(Command::Open(url)) = app.apply(Action::OpenBahn) else {
        panic!("no url");
    };
    assert!(url.contains("hd=2026-05-18T09:12:00"), "{url}");
    app.select_trip(TripId(1));
    let Some(Command::Open(url)) = app.apply(Action::OpenBahn) else {
        panic!("no url");
    };
    assert!(url.contains("hd=2026-05-18T06:12:00"), "{url}");
    assert_eq!(
        app.apply(Action::OpenLde),
        Some(Command::Open(booking::LDE_PLANNER.to_owned()))
    );
}
