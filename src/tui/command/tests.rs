use super::*;
use crate::tui::frame::{CommandError, ParsedCommand, parse_command};

/// Types `text` into a new line of `tab`.
fn typed(tab: Tab, text: &str) -> CommandLine {
    let mut line = CommandLine::new(tab);
    line.field = TextField::from(text);
    line
}

fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::from(code)
}

/// The names of the commands of `tab`.
fn names(tab: Tab) -> Vec<&'static str> {
    of(tab).iter().map(|spec| spec.name).collect()
}

#[test]
fn every_tab_has_the_shared_commands_and_the_commands_of_its_own() {
    for tab in Tab::ALL {
        let names = names(tab);
        for name in [
            "delete",
            "gear",
            "help",
            "quit",
            "routes",
            "sheet",
            "transport",
            "weather",
        ] {
            assert!(names.contains(&name), "{tab:?} lacks {name}");
        }
        let reloads = names.contains(&"reload");
        assert_eq!(
            reloads,
            matches!(tab, Tab::Weather | Tab::Routes),
            "{tab:?}"
        );
        for name in ["import", "split", "group", "rename"] {
            assert_eq!(names.contains(&name), tab == Tab::Routes, "{tab:?} {name}");
        }
        assert_eq!(names.contains(&"template"), tab == Tab::Gear, "{tab:?}");
        // The tables call `plain` in a const, so the run of the tests calls it once more here.
        assert!(!plain("quit", "quit glisr", Command::Quit).asks);
        assert_eq!(
            names.contains(&"merge"),
            matches!(tab, Tab::Routes | Tab::Gear),
            "{tab:?}"
        );
    }
}

#[test]
fn the_names_are_sorted_and_each_has_a_line_for_help() {
    for tab in Tab::ALL {
        let names = names(tab);
        let mut sorted = names.clone();
        sorted.sort_unstable();
        assert_eq!(names, sorted, "{tab:?}");
        for spec in of(tab) {
            assert!(!spec.about.is_empty());
            assert!(spec.about.len() <= 40, "{}", spec.about);
            assert_eq!(spec.asks, spec.command == Command::Delete, "{}", spec.name);
            assert_eq!(
                spec.takes_args,
                spec.command == Command::Rename,
                "{}",
                spec.name
            );
        }
    }
}

#[test]
fn the_table_parses_the_bang_of_delete_and_the_name_of_rename() {
    let routes = of(Tab::Routes);
    assert_eq!(
        parse_command(routes, "delete!"),
        Ok(Some(ParsedCommand {
            command: Command::Delete,
            bang: true,
            args: "",
        }))
    );
    assert_eq!(
        parse_command(routes, " rename  Ridge walk "),
        Ok(Some(ParsedCommand {
            command: Command::Rename,
            bang: false,
            args: "Ridge walk",
        }))
    );
    let error = parse_command(routes, "merge!").unwrap_err();
    assert_eq!(error.to_string(), "no ! for :merge");
    assert_eq!(
        parse_command(of(Tab::Weather), "split"),
        Err(CommandError::Unknown("split".to_owned()))
    );
}

#[test]
fn the_line_takes_text_completes_runs_and_closes() {
    let mut line = CommandLine::new(Tab::Weather);
    for character in "qu".chars() {
        assert_eq!(line.key(&key(KeyCode::Char(character))), Step::Stay);
    }
    assert_eq!(line.key(&key(KeyCode::Tab)), Step::Stay);
    assert_eq!(line.field.text(), "quit");
    assert_eq!(line.key(&key(KeyCode::Enter)), Step::Run("quit".to_owned()));
    assert_eq!(line.key(&key(KeyCode::Esc)), Step::Close);
}

#[test]
fn the_names_follow_the_typed_text_and_an_empty_line_names_none() {
    let mut line = typed(Tab::Routes, "r");
    assert_eq!(line.candidates(), ["reload", "rename", "routes"]);
    line.key(&key(KeyCode::Char('e')));
    assert_eq!(line.candidates(), ["reload", "rename"]);
    line.key(&key(KeyCode::Tab));
    assert_eq!(line.field.text(), "re");
    line.key(&key(KeyCode::Char('n')));
    line.key(&key(KeyCode::Char(' ')));
    assert!(line.candidates().is_empty(), "past the name");
    assert!(CommandLine::new(Tab::Gear).candidates().is_empty());
}

#[test]
fn backspace_closes_only_an_empty_line_and_a_release_does_nothing() {
    let mut line = typed(Tab::Gear, "g");
    assert_eq!(line.key(&key(KeyCode::Backspace)), Step::Stay);
    assert_eq!(line.field.text(), "");
    assert_eq!(line.key(&key(KeyCode::Backspace)), Step::Close);
    let mut release = key(KeyCode::Esc);
    release.kind = KeyEventKind::Release;
    assert_eq!(line.key(&release), Step::Stay);
    let back_tab = KeyEvent::new(KeyCode::Tab, KeyModifiers::SHIFT);
    assert_eq!(line.key(&back_tab), Step::Stay);
    assert_eq!(line.field.text(), "");
}

#[test]
fn only_a_plain_colon_opens_the_line() {
    assert!(opens(&key(KeyCode::Char(':'))));
    assert!(opens(&KeyEvent::new(
        KeyCode::Char(':'),
        KeyModifiers::SHIFT
    )));
    assert!(!opens(&KeyEvent::new(
        KeyCode::Char(':'),
        KeyModifiers::CONTROL
    )));
    assert!(!opens(&key(KeyCode::Char(';'))));
    let mut release = key(KeyCode::Char(':'));
    release.kind = KeyEventKind::Release;
    assert!(!opens(&release));
}

/// The message row of 40 cells with `line` in it.
fn row(line: &CommandLine) -> String {
    let buffer = frame::buffer::drawn(40, 1, |frame| {
        frame::draw_omnibox(frame, frame.area(), &line.view());
    });
    frame::buffer::rows(&buffer).concat()
}

#[test]
fn the_view_shows_the_colon_the_text_and_the_matching_names() {
    let line = typed(Tab::Weather, "r");
    let shown = row(&line);
    assert!(shown.starts_with(":r"), "{shown}");
    assert!(shown.contains("reload  routes"), "{shown}");
}

#[test]
fn the_help_box_lists_each_command_of_the_tab_and_fits_80_columns() {
    let lines = help::lines(of(Tab::Gear));
    let text: Vec<String> = lines.iter().map(ToString::to_string).collect();
    assert!(text[0].starts_with(":delete"), "{text:?}");
    assert!(!text.iter().any(|line| line.contains(":reload")));
    assert!(text.iter().any(|line| line.contains(":template")));
    let buffer = frame::buffer::drawn(80, 26, |frame| help::draw(frame, of(Tab::Routes)));
    let screen = frame::buffer::rows(&buffer).join("\n");
    assert!(screen.contains("glisr commands"), "{screen}");
    assert!(
        screen.contains(":reload     fetch again, as r does"),
        "{screen}"
    );
    assert!(screen.contains(":merge"), "{screen}");
    assert!(screen.contains("? shows the keys."), "{screen}");
}
