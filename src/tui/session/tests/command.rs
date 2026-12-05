//! The command line of `:` in each tab: open, close, Tab, the errors, `:help`, `:quit`, the tab
//! commands, `:delete` with its question and `:reload`.

use super::*;
use crate::{import, model::Place, tui::session::command::CommandTab};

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
pub(super) fn session_with_places(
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
pub(super) fn command(session: &mut Session, line: &str) -> bool {
    press(session, ":");
    press(session, line);
    session.on_event(&key(KeyCode::Enter))
}

/// The name in the mode block of the current tab.
pub(super) fn mode(session: &Session) -> &'static str {
    match session.bar.current {
        Tab::Weather => session.weather.app.mode().name(),
        Tab::Routes => session.routes.app.mode().name(),
        Tab::Transport => session.transport.app.mode().name(),
        Tab::Gear => session.gear.app.mode().name(),
    }
}

/// The message of the current tab: the error, else the text.
pub(super) fn message(session: &Session) -> String {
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
