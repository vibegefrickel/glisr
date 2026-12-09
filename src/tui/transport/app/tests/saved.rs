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
    app.select_transport(TransportId(3));
    app.apply(Action::Remove);
    assert_eq!(
        question(&app).text,
        "Remove the transport Ashford → Stop 3 on Mon 1 Jun 08:00?"
    );
    assert_eq!(question(&app).view().cancel, "keep");
    assert_eq!(
        app.question_key(&key(KeyCode::Char('y'))),
        Some(Command::Remove(TransportId(3)))
    );
}

#[test]
fn x_names_the_way_back_of_a_transport_that_has_one() {
    let mut app = app();
    app.select_transport(TransportId(1));
    app.apply(Action::Remove);
    assert_eq!(
        question(&app).text,
        "Remove the transport Ashford → Example Village on Mon 18 May 06:12 and its way back?"
    );
}

#[test]
fn a_on_a_transport_without_a_link_picks_the_adventure_and_links_it() {
    let mut app = app();
    app.select_transport(TransportId(3));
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
    assert_eq!(
        app.pick_key(&key(KeyCode::Enter)),
        Some(Command::Link(TransportId(3), AdventureId(3)))
    );
    assert_eq!(app.overlay, None);
}

#[test]
fn an_adventure_with_a_transport_asks_before_the_link_replaces_it() {
    let mut app = app();
    app.select_transport(TransportId(4));
    app.apply(Action::Attach);
    for character in "ridge".chars() {
        app.pick_key(&key(KeyCode::Char(character)));
    }
    assert_eq!(app.pick_key(&key(KeyCode::Enter)), None);
    assert_eq!(
        question(&app).text,
        "\"Ridge Trail\" has the transport Ashford → Example Village on Mon 18 May 06:12. Replace \
         it?"
    );
    assert_eq!(question(&app).view().answers, [('y', "replace")]);
    assert_eq!(
        app.question_key(&key(KeyCode::Char('y'))),
        Some(Command::Link(TransportId(4), AdventureId(1)))
    );
}

#[test]
fn a_on_a_linked_transport_drops_its_link() {
    let mut app = app();
    app.select_transport(TransportId(1));
    assert_eq!(
        app.apply(Action::Attach),
        Some(Command::Unlink(TransportId(1)))
    );
}

#[test]
fn the_picker_of_a_closes_with_esc_and_stays_without_a_choice() {
    let mut app = app();
    app.select_transport(TransportId(3));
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
    app.select_transport(TransportId(1));
    assert_eq!(
        app.apply(Action::OpenRoutes),
        Some(Command::Navigate(Navigate::Routes(AdventureId(1))))
    );
    app.select_transport(TransportId(3));
    assert_eq!(app.apply(Action::OpenRoutes), None);
    assert!(app.status.text.contains("has no adventure"));
    app.cursor = 0;
    assert_eq!(app.apply(Action::OpenRoutes), None);
}

#[test]
fn gp_opens_the_packing_list_of_the_adventure_of_a_linked_transport() {
    let mut app = app();
    app.select_transport(TransportId(1));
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
    app.select_transport(TransportId(4));
    assert_eq!(app.apply(Action::OpenList), None);
    assert!(app.status.text.contains("has no adventure"));
    app.cursor = 0;
    assert_eq!(app.apply(Action::OpenList), None);
}

#[test]
fn od_opens_bahn_de_with_the_result_or_the_selected_way_and_ol_opens_l_de() {
    let mut app = app();
    assert_eq!(
        app.apply(Action::OpenBahn),
        Some(Command::Open(booking::BAHN_SEARCH.to_owned()))
    );
    app.results = Some(Results {
        edges: Neighbours::default(),
        search: list_search(),
        found: vec![found("2026-05-18T09:12:00Z", "2026-05-18T11:00:00Z")],
        cursor: 0,
    });
    let Some(Command::Open(url)) = app.apply(Action::OpenBahn) else {
        panic!("no url");
    };
    assert!(url.contains("hd=2026-05-18T11:12:00"), "{url}");
    app.select_transport(TransportId(1));
    let Some(Command::Open(url)) = app.apply(Action::OpenBahn) else {
        panic!("no url");
    };
    assert!(url.contains("hd=2026-05-18T08:12:00"), "{url}");
    app.apply(Action::Right);
    app.apply(Action::Down);
    assert_eq!(app.way, Direction::Return);
    let Some(Command::Open(url)) = app.apply(Action::OpenBahn) else {
        panic!("no url");
    };
    assert!(url.contains("hd=2026-05-20T17:00:00"), "{url}");
    app.apply(Action::Up);
    assert_eq!(app.way, Direction::Outbound);
    app.select_transport(TransportId(3));
    app.apply(Action::Down);
    assert_eq!(app.way, Direction::Outbound);
    assert_eq!(
        app.apply(Action::OpenLde),
        Some(Command::Open(booking::LDE_PLANNER.to_owned()))
    );
}
