//! The command line of `:` in each tab: open, close, Tab, the errors, `:help`, `:quit`, the tab
//! commands, `:delete` with its question and `:reload`.

use tuilibr::text_field::TextField;

use super::{transport_links::give_transport, *};
use crate::{
    geo::search::Hit,
    http::server::{Reply, Server},
    import,
    model::Place,
    tui::{
        gear::app::Selection,
        routes::app::{DetailBox, Pane},
        session::command::{CommandTab, NOTHING_SELECTED},
        transport::app::{Field, PlacePicker},
        weather::app::tests::places,
    },
};

/// The CSV fixture of the import, with invented gear.
const EXAMPLE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/src/import/fixtures/example.csv"
);

/// Imports the fixture into the store below `dir` as the list `name`.
fn import_list(dir: &tempfile::TempDir, name: &str) {
    let store = Store::open(Paths::below(dir.path()).database_file()).unwrap();
    import::import(&store, Path::new(EXAMPLE), Some(name), &mut Vec::new()).unwrap();
}

/// A session with `places` in the Weather tab and the lists `Test Trip` and `Second Trip` in the
/// store and in the Gear tab. No fetch starts, because only the loop starts it.
fn session_with_places(
    dir: &tempfile::TempDir,
    places: Vec<Place>,
) -> (Session, mpsc::UnboundedReceiver<Msg>) {
    import_list(dir, "Test Trip");
    import_list(dir, "Second Trip");
    let paths = Paths::below(dir.path());
    let store = Store::open(paths.database_file()).unwrap();
    let library = store.load().unwrap();
    let (tx, messages) = mpsc::unbounded_channel();
    let data = (library, places, Vec::new());
    let start = Start::without_kitty();
    let session = Session::new(&config(), paths, store, data, start, tx);
    (session, messages)
}

/// Types `:`, then `line`, then Enter. The result is `true` when the session quits.
fn command(session: &mut Session, line: &str) -> bool {
    press(session, ":");
    press(session, line);
    session.on_event(&key(KeyCode::Enter))
}

/// The name in the mode block of the current tab.
fn mode(session: &Session) -> &'static str {
    match session.bar.current {
        Tab::Weather => session.weather.app.mode().name(),
        Tab::Routes => session.routes.app.mode().name(),
        Tab::Transport => session.transport.app.mode().name(),
        Tab::Gear => session.gear.app.mode().name(),
    }
}

/// The message of the current tab: the error, else the text.
fn message(session: &Session) -> String {
    let (text, error) = match session.bar.current {
        Tab::Weather => (
            &session.weather.app.status.text,
            &session.weather.app.status.error,
        ),
        Tab::Routes => (
            &session.routes.app.status.text,
            &session.routes.app.status.error,
        ),
        Tab::Transport => (
            &session.transport.app.status.text,
            &session.transport.app.status.error,
        ),
        Tab::Gear => (
            &session.gear.app.status.text,
            &session.gear.app.status.error,
        ),
    };
    error.clone().unwrap_or_else(|| text.clone())
}

#[tokio::test]
async fn colon_opens_the_command_line_in_each_tab_and_esc_closes_it() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = session_with(&dir, &adventures());
    for tab in Tab::ALL {
        session.change_tab(tab);
        press(&mut session, ":he");
        assert_eq!(mode(&session), "COMMAND", "{tab:?}");
        let screen = drawn(&mut session);
        assert!(screen.contains(":he"), "{tab:?}: {screen}");
        assert!(!session.on_event(&key(KeyCode::Esc)));
        assert_eq!(mode(&session), "NORMAL", "{tab:?}");
        assert_eq!(session.bar.current, tab);
    }
}

#[test]
fn the_line_takes_the_letters_of_the_tab_keys_and_backspace_closes_an_empty_line() {
    let (_dir, mut session) = session();
    press(&mut session, ":Lq");
    assert_eq!(session.bar.current, Tab::Weather);
    assert_eq!(mode(&session), "COMMAND");
    for _ in 0..2 {
        session.on_event(&key(KeyCode::Backspace));
    }
    assert_eq!(mode(&session), "COMMAND");
    session.on_event(&key(KeyCode::Backspace));
    assert_eq!(mode(&session), "NORMAL");
    // A paste or a focus change does not close the line.
    press(&mut session, ":");
    session.on_event(&Event::FocusGained);
    assert_eq!(mode(&session), "COMMAND");
}

#[test]
fn ctrl_c_quits_on_the_command_line() {
    let (_dir, mut session) = session();
    press(&mut session, ":");
    let control_c = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
    assert!(session.on_event(&Event::Key(control_c)));
}

#[test]
fn a_click_closes_the_command_line_and_reaches_the_tab() {
    let (_dir, mut session) = session();
    drawn(&mut session);
    press(&mut session, ":qu");
    let routes = session.bar.areas[1];
    assert!(!session.on_event(&click(routes.x, routes.y)));
    assert_eq!(session.bar.current, Tab::Routes);
    assert_eq!(session.weather.app.mode().name(), "NORMAL");
    // A pointer move leaves the line open.
    press(&mut session, ":");
    session.on_event(&mouse(MouseEventKind::Moved));
    assert_eq!(mode(&session), "COMMAND");
}

#[test]
fn the_wheel_keeps_the_line_and_its_text() {
    let (_dir, mut session) = session();
    press(&mut session, ":dele");
    for kind in [MouseEventKind::ScrollDown, MouseEventKind::ScrollUp] {
        assert!(!session.on_event(&mouse(kind)));
    }
    assert_eq!(mode(&session), "COMMAND");
    assert!(drawn(&mut session).contains(":dele"));
}

#[tokio::test]
async fn colon_does_not_open_the_line_over_the_help_or_a_prompt() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = session_with(&dir, &adventures());
    for tab in Tab::ALL {
        session.change_tab(tab);
        press(&mut session, "?:");
        assert_eq!(mode(&session), "NORMAL", "{tab:?}: the help takes the key");
    }
    session.change_tab(Tab::Weather);
    press(&mut session, "a:");
    assert_eq!(mode(&session), "ADD");
    assert_eq!(session.weather.app.input.text(), ":");
}

#[test]
fn tab_completes_one_name_and_shows_several_names() {
    let (_dir, mut session) = session();
    press(&mut session, ":h");
    session.on_event(&key(KeyCode::Tab));
    assert!(drawn(&mut session).contains(":help"));
    session.on_event(&key(KeyCode::Esc));
    press(&mut session, ":r");
    session.on_event(&key(KeyCode::Tab));
    let screen = drawn(&mut session);
    assert!(screen.contains("reload  routes"), "{screen}");
    // The Gear tab has no `:reload`, so `r` finds one name.
    session.on_event(&key(KeyCode::Esc));
    session.change_tab(Tab::Gear);
    press(&mut session, ":r");
    session.on_event(&key(KeyCode::Tab));
    assert!(drawn(&mut session).contains(":routes"));
}

#[test]
fn an_unknown_command_a_command_of_another_tab_and_a_wrong_bang_show_an_error() {
    let (_dir, mut session) = session();
    assert!(!command(&mut session, "fly"));
    assert_eq!(mode(&session), "NORMAL");
    assert_eq!(message(&session), "unknown command: fly");
    assert!(drawn(&mut session).contains("unknown command: fly"));
    session.change_tab(Tab::Transport);
    command(&mut session, "reload");
    assert_eq!(message(&session), "unknown command: reload");
    session.change_tab(Tab::Gear);
    command(&mut session, "quit!");
    assert_eq!(message(&session), "no ! for :quit");
    session.change_tab(Tab::Routes);
    command(&mut session, "fly!");
    assert_eq!(message(&session), "unknown command: fly!");
    // Only a tab with a fetch key lists `:reload`. The default action of the others is none.
    CommandTab::reload(&mut session.gear);
    assert_eq!(session.gear.app.status.text, "");
    // An empty line runs nothing.
    assert!(!command(&mut session, ""));
    assert_eq!(message(&session), "");
}

#[tokio::test]
async fn help_shows_the_commands_of_each_tab_and_any_key_closes_it() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = session_with(&dir, &adventures());
    for tab in Tab::ALL {
        session.change_tab(tab);
        command(&mut session, "help");
        assert_eq!(mode(&session), "HELP", "{tab:?}");
        let screen = drawn(&mut session);
        assert!(screen.contains("glisr commands"), "{tab:?}: {screen}");
        assert!(screen.contains(":delete"), "{tab:?}: {screen}");
        let reload = matches!(tab, Tab::Weather | Tab::Routes);
        assert_eq!(screen.contains(":reload"), reload, "{tab:?}: {screen}");
        press(&mut session, "z");
        assert_eq!(mode(&session), "NORMAL", "{tab:?}");
    }
}

#[test]
fn quit_quits_and_the_tab_commands_change_the_tab() {
    let (_dir, mut session) = session();
    for (line, tab) in [
        ("gear", Tab::Gear),
        ("transport", Tab::Transport),
        ("routes", Tab::Routes),
        ("weather", Tab::Weather),
    ] {
        assert!(!command(&mut session, line));
        assert_eq!(session.bar.current, tab, "{line}");
    }
    assert!(command(&mut session, "quit"));
}

#[test]
fn delete_asks_before_it_removes_the_selected_place() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = session_with_places(&dir, places());
    let count = session.weather.app.places.len();
    let first = session.weather.app.selected_place().unwrap().id();
    command(&mut session, "delete");
    assert_eq!(mode(&session), "CONFIRM");
    // `n` is no answer: the question stays, and Esc keeps the place.
    press(&mut session, "n");
    assert_eq!(mode(&session), "CONFIRM");
    session.on_event(&key(KeyCode::Esc));
    assert_eq!(session.weather.app.places.len(), count);
    command(&mut session, "delete");
    press(&mut session, "y");
    assert_eq!(session.weather.app.places.len(), count - 1);
    assert!(
        session
            .weather
            .app
            .places
            .iter()
            .all(|place| place.id() != first)
    );
    command(&mut session, "delete!");
    assert_eq!(mode(&session), "NORMAL");
    assert_eq!(session.weather.app.places.len(), count - 2);
    let store = Store::open(Paths::below(dir.path()).database_file()).unwrap();
    assert_eq!(store.places().unwrap().len(), count - 2);
}

#[test]
fn delete_without_a_selection_says_so_in_each_tab() {
    let (_dir, mut session) = session();
    session.gear.app.select(Selection::Closet);
    for tab in Tab::ALL {
        session.change_tab(tab);
        command(&mut session, "delete");
        assert_eq!(mode(&session), "NORMAL", "{tab:?}");
        assert_eq!(message(&session), NOTHING_SELECTED, "{tab:?}");
    }
}

#[test]
fn delete_in_the_gear_tab_runs_x_of_the_view() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = session_with_places(&dir, Vec::new());
    session.change_tab(Tab::Gear);
    let list = session.gear.app.library.lists[0].id;
    session.gear.app.select(Selection::List(list));
    command(&mut session, "delete");
    assert_eq!(mode(&session), "CONFIRM");
    assert!(drawn(&mut session).contains("remove the list Test Trip"));
    press(&mut session, "n");
    session.on_event(&key(KeyCode::Esc));
    assert_eq!(session.gear.app.library.lists.len(), 2);
    command(&mut session, "delete");
    press(&mut session, "y");
    assert_eq!(session.gear.app.library.lists.len(), 1);
    let list = session.gear.app.library.lists[0].id;
    session.gear.app.select(Selection::List(list));
    command(&mut session, "delete!");
    assert_eq!(mode(&session), "NORMAL");
    assert!(session.gear.app.library.lists.is_empty());
}

#[tokio::test]
async fn delete_in_the_routes_tab_removes_the_adventure_of_the_view() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = session_with(&dir, &adventures());
    session.change_tab(Tab::Routes);
    let count = session.routes.app.adventures.len();
    command(&mut session, "delete");
    assert_eq!(mode(&session), "CONFIRM");
    assert!(drawn(&mut session).contains("with its tracks"));
    press(&mut session, "n");
    session.on_event(&key(KeyCode::Esc));
    assert_eq!(session.routes.app.adventures.len(), count);
    command(&mut session, "delete");
    press(&mut session, "y");
    assert_eq!(session.routes.app.adventures.len(), count - 1);
    command(&mut session, "delete!");
    assert_eq!(mode(&session), "NORMAL");
    assert_eq!(session.routes.app.adventures.len(), count - 2);
    let store = Store::open(Paths::below(dir.path()).database_file()).unwrap();
    assert_eq!(store.adventures().unwrap().len(), count - 2);
}

#[tokio::test]
async fn delete_in_the_transport_tab_removes_the_selected_transport() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = session_with(&dir, &adventures());
    give_transport(&dir, &[AdventureId(1), AdventureId(2)]);
    session.change_tab(Tab::Transport);
    press(&mut session, "j");
    command(&mut session, "delete");
    assert_eq!(mode(&session), "CONFIRM");
    press(&mut session, "n");
    session.on_event(&key(KeyCode::Esc));
    assert_eq!(session.transport.app.transports.len(), 2);
    command(&mut session, "delete");
    press(&mut session, "y");
    assert_eq!(session.transport.app.transports.len(), 1);
    command(&mut session, "delete!");
    assert_eq!(mode(&session), "NORMAL");
    assert!(session.transport.app.transports.is_empty());
}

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
async fn delete_in_the_details_removes_the_adventure_and_on_the_links_box_the_link() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = session_with(&dir, &adventures());
    session.change_tab(Tab::Routes);
    let count = session.routes.app.adventures.len();
    // Enter gives the focus to the Map box, and `:delete` asks for the adventure.
    session.on_event(&key(KeyCode::Enter));
    assert_eq!(session.routes.app.focused_box(), Some(DetailBox::Map));
    command(&mut session, "delete");
    assert_eq!(mode(&session), "CONFIRM");
    assert!(drawn(&mut session).contains("with its tracks"));
    session.on_event(&key(KeyCode::Esc));
    // Inside the Map box, `:delete!` removes it at once.
    session.on_event(&key(KeyCode::Enter));
    press(&mut session, "i");
    assert_eq!(session.routes.app.inside_box(), Some(DetailBox::Map));
    command(&mut session, "delete!");
    assert_eq!(session.routes.app.adventures.len(), count - 1);
    // On the Links box, `:delete` asks for the link under the cursor.
    let with_link = session
        .routes
        .app
        .order
        .iter()
        .position(|&index| !session.routes.app.adventures[index].links.is_empty())
        .unwrap();
    session.routes.app.select(with_link);
    session.routes.app.pane = Pane::Details;
    session.routes.app.focus(DetailBox::Links);
    command(&mut session, "delete");
    assert_eq!(session.routes.app.inside_box(), Some(DetailBox::Links));
    assert!(drawn(&mut session).contains("remove the link"));
    session.on_event(&key(KeyCode::Esc));
    assert_eq!(session.routes.app.adventures.len(), count - 1);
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
