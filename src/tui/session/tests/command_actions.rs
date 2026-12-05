//! The tab commands of the command line: `:reload`, `:rename`, `:merge`, `:split`, `:group`,
//! `:template` and the waiting hits.

use tuilibr::text_field::TextField;

use super::{
    command::{command, message, mode, session_with_places},
    transport_links::give_transport,
    *,
};
use crate::{
    geo::search::Hit,
    http::server::{Reply, Server},
    tui::{
        gear::app::Selection,
        routes::app::{DetailBox, Pane},
        transport::app::{Field, PlacePicker},
        weather::app::tests::places,
    },
};

/// Hits of a place name that wait while a dialog is open.
fn waiting_hits() -> PlacePicker {
    PlacePicker {
        field: Field::To,
        stops: false,
        hits: vec![Hit {
            name: "Fernhill".to_owned(),
            region: None,
            country: None,
            country_code: None,
            latitude: 50.0,
            longitude: 10.0,
            timezone: None,
        }],
        filter: TextField::default(),
        cursor: 0,
    }
}

#[tokio::test]
async fn hits_that_arrive_under_the_line_wait_until_the_command_closes() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = session_with(&dir, &adventures());
    give_transport(&dir, &[AdventureId(1), AdventureId(2)]);
    session.change_tab(Tab::Transport);
    // `:help`: the hits wait under the box, and the key that closes it opens them.
    press(&mut session, ":help");
    session.transport.app.ready = Some(waiting_hits());
    session.on_event(&key(KeyCode::Enter));
    assert_eq!(mode(&session), "HELP");
    assert!(session.transport.app.ready.is_some());
    press(&mut session, "z");
    assert_eq!(mode(&session), "PICK");
    session.on_event(&key(KeyCode::Esc));
    session.on_event(&key(KeyCode::Esc));
    // `:delete`: the question is about the transport in view, and the hits wait.
    press(&mut session, "jj");
    press(&mut session, ":delete");
    session.transport.app.ready = Some(waiting_hits());
    session.on_event(&key(KeyCode::Enter));
    assert_eq!(mode(&session), "CONFIRM");
    let screen = drawn(&mut session);
    assert!(screen.contains("Remove the transport"), "{screen}");
    session.on_event(&key(KeyCode::Esc));
    assert_eq!(mode(&session), "PICK");
    assert_eq!(session.transport.app.transports.len(), 2);
    // Esc on the line lets the waiting hits open too.
    session.on_event(&key(KeyCode::Esc));
    session.on_event(&key(KeyCode::Esc));
    press(&mut session, ":");
    session.transport.app.ready = Some(waiting_hits());
    session.on_event(&key(KeyCode::Esc));
    assert_eq!(mode(&session), "PICK");
}

#[tokio::test]
async fn reload_fetches_the_places_and_the_areas_as_r_does() {
    let dir = tempfile::tempdir().unwrap();
    let server = Server::start(vec![("/v1/forecast", Reply::ok(ONE_PLACE))]).await;
    let (mut session, _messages) = session_with_places(&dir, places());
    session.weather.site = server.base().to_owned();
    assert!(!session.weather.app.fetching);
    command(&mut session, "reload");
    assert!(session.weather.app.fetching);
    // `Lake Loop` has no track, so `:reload` says that it has no areas. The command has no
    // focus: it works in the list and in every box, while `r` works only in two boxes.
    let (mut session, _messages) = session_with(&dir, &adventures());
    session.change_tab(Tab::Routes);
    session.routes.app.select(1);
    command(&mut session, "reload");
    assert!(
        message(&session).contains("so no areas"),
        "{}",
        message(&session)
    );
    session.routes.app.pane = Pane::Details;
    session.routes.app.focus(DetailBox::Map);
    command(&mut session, "reload");
    assert!(
        message(&session).contains("so no areas"),
        "{}",
        message(&session)
    );
}

#[tokio::test]
async fn rename_takes_the_new_name_or_opens_the_prompt() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = session_with(&dir, &adventures());
    session.change_tab(Tab::Routes);
    let id = session.routes.app.selected().unwrap().id;
    let old = session.routes.app.selected().unwrap().name.clone();
    command(&mut session, "rename");
    assert_eq!(mode(&session), "EDIT");
    assert!(drawn(&mut session).contains(&old));
    session.on_event(&key(KeyCode::Esc));
    command(&mut session, "rename  Coast walk ");
    assert_eq!(mode(&session), "NORMAL");
    assert_eq!(session.routes.app.selected().unwrap().id, id);
    assert_eq!(session.routes.app.selected().unwrap().name, "Coast walk");
    let store = Store::open(Paths::below(dir.path()).database_file()).unwrap();
    let stored = store.adventures().unwrap();
    let renamed = stored.iter().find(|adventure| adventure.id == id).unwrap();
    assert_eq!(renamed.name, "Coast walk");
}

#[tokio::test]
async fn merge_split_and_group_run_the_actions_without_a_key() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = session_with(&dir, &adventures());
    session.change_tab(Tab::Routes);
    let id = session.routes.app.selected().unwrap().id;
    command(&mut session, "merge");
    assert_eq!(mode(&session), "MERGE");
    session.on_event(&key(KeyCode::Esc));
    command(&mut session, "split");
    assert!(message(&session).ends_with("A split needs a planned and a tracked track."));
    let group = session.routes.app.selected().unwrap().group;
    command(&mut session, "group");
    assert_eq!(session.routes.app.selected().unwrap().id, id);
    assert_eq!(session.routes.app.selected().unwrap().group, !group);
    // The commands of the Routes tab are unknown in the other tabs.
    session.change_tab(Tab::Weather);
    command(&mut session, "split");
    assert_eq!(message(&session), "unknown command: split");
    session.change_tab(Tab::Routes);
    command(&mut session, "merge!");
    assert_eq!(message(&session), "no ! for :merge");
}

#[test]
fn template_and_merge_of_the_gear_tab_run_the_actions_without_a_key() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = session_with_places(&dir, Vec::new());
    session.change_tab(Tab::Gear);
    let list = session.gear.app.library.lists[0].id;
    session.gear.app.select(Selection::List(list));
    let template = session.gear.app.library.list(list).unwrap().template;
    command(&mut session, "template");
    assert_eq!(
        session.gear.app.library.list(list).unwrap().template,
        !template
    );
    session.gear.app.select(Selection::Closet);
    session.gear.app.pane = crate::tui::gear::app::Pane::Content;
    let item = session
        .gear
        .app
        .content_lines()
        .iter()
        .position(|line| matches!(line, crate::tui::gear::app::ContentLine::Item(_)))
        .unwrap();
    session.gear.app.select_line(item);
    command(&mut session, "merge");
    assert_eq!(mode(&session), "PICK");
}

#[test]
fn template_and_merge_of_the_gear_tab_without_a_target_say_so() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = session_with_places(&dir, Vec::new());
    session.change_tab(Tab::Gear);
    let list = session.gear.app.library.lists[0].id;
    session.gear.app.select(Selection::List(list));
    command(&mut session, "merge");
    assert_eq!(message(&session), "no item selected to merge");
    session.gear.app.select(Selection::Closet);
    command(&mut session, "template");
    assert_eq!(message(&session), "no list selected to change");
    assert_eq!(mode(&session), "NORMAL");
}
