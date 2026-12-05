use super::*;
use crate::tui::frame;

/// Types `text` into a new line.
fn typed(text: &str) -> CommandLine {
    CommandLine {
        field: TextField::from(text),
        candidates: Vec::new(),
    }
}

fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::from(code)
}

#[test]
fn every_tab_has_the_shared_commands_and_only_weather_and_routes_reload_and_routes_imports() {
    for tab in Tab::ALL {
        let names = candidates("", of(tab));
        for name in [
            "delete",
            "gear",
            "help",
            "quit",
            "routes",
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
        assert_eq!(names.contains(&"import"), tab == Tab::Routes, "{tab:?}");
    }
    assert_eq!(complete("im", of(Tab::Routes)).0, "import");
}

#[test]
fn the_names_are_sorted_and_each_has_a_line_for_help() {
    let names = candidates("", of(Tab::Weather));
    let mut sorted = names.clone();
    sorted.sort_unstable();
    assert_eq!(names, sorted);
    for command in of(Tab::Weather) {
        assert!(!command.about().is_empty());
        assert!(command.about().len() <= 40, "{}", command.about());
    }
}

#[test]
fn parse_reads_a_name_the_bang_and_a_blank_line() {
    let commands = of(Tab::Weather);
    assert_eq!(parse("  ", commands), Ok(None));
    assert_eq!(
        parse(" quit ", commands),
        Ok(Some(Parsed {
            command: Command::Quit,
            bang: false
        }))
    );
    assert_eq!(
        parse("delete!", commands),
        Ok(Some(Parsed {
            command: Command::Delete,
            bang: true
        }))
    );
}

#[test]
fn parse_rejects_an_unknown_name_a_command_of_another_tab_and_a_bang_without_question() {
    assert_eq!(
        parse("fly", of(Tab::Weather)),
        Err(ParseError::Unknown("fly".to_owned()))
    );
    assert_eq!(
        parse("reload", of(Tab::Gear)),
        Err(ParseError::Unknown("reload".to_owned()))
    );
    let error = parse("quit!", of(Tab::Gear)).unwrap_err();
    assert_eq!(error, ParseError::NoBang("quit"));
    assert_eq!(error.to_string(), "no ! for :quit");
    assert_eq!(
        ParseError::Unknown("fly".to_owned()).to_string(),
        "unknown command: fly"
    );
}

#[test]
fn complete_fills_one_match_and_lists_several() {
    let commands = of(Tab::Weather);
    assert_eq!(complete("he", commands), ("help".to_owned(), Vec::new()));
    assert_eq!(
        complete("r", commands),
        ("r".to_owned(), vec!["reload", "routes"])
    );
    assert_eq!(complete("z", commands), ("z".to_owned(), Vec::new()));
    assert_eq!(
        complete("delete!", commands),
        ("delete!".to_owned(), Vec::new())
    );
    assert_eq!(
        complete("r", of(Tab::Gear)),
        ("routes".to_owned(), Vec::new())
    );
    assert_eq!(
        complete("t", commands),
        ("transport".to_owned(), Vec::new())
    );
    assert_eq!(shared_prefix(&[]), "");
    assert_eq!(shared_prefix(&["transport", "track"]), "tra");
}

#[test]
fn the_line_takes_text_completes_runs_and_closes() {
    let commands = of(Tab::Weather);
    let mut line = CommandLine::default();
    for character in "qu".chars() {
        assert_eq!(
            line.key(&key(KeyCode::Char(character)), commands),
            Step::Stay
        );
    }
    assert_eq!(line.key(&key(KeyCode::Tab), commands), Step::Stay);
    assert_eq!(line.field.text(), "quit");
    assert_eq!(
        line.key(&key(KeyCode::Enter), commands),
        Step::Run("quit".to_owned())
    );
    assert_eq!(line.key(&key(KeyCode::Esc), commands), Step::Close);
}

#[test]
fn an_edit_drops_the_names_of_the_last_tab_and_a_move_keeps_them() {
    let commands = of(Tab::Weather);
    let mut line = typed("r");
    line.key(&key(KeyCode::Tab), commands);
    assert_eq!(line.candidates, ["reload", "routes"]);
    line.key(&key(KeyCode::Left), commands);
    assert_eq!(line.candidates, ["reload", "routes"]);
    line.key(&key(KeyCode::End), commands);
    line.key(&key(KeyCode::Char('o')), commands);
    assert!(line.candidates.is_empty());
    assert_eq!(line.field.text(), "ro");
}

#[test]
fn backspace_closes_only_an_empty_line_and_a_release_does_nothing() {
    let commands = of(Tab::Gear);
    let mut line = typed("g");
    assert_eq!(line.key(&key(KeyCode::Backspace), commands), Step::Stay);
    assert_eq!(line.field.text(), "");
    assert_eq!(line.key(&key(KeyCode::Backspace), commands), Step::Close);
    let mut release = key(KeyCode::Esc);
    release.kind = KeyEventKind::Release;
    assert_eq!(line.key(&release, commands), Step::Stay);
    let back_tab = KeyEvent::new(KeyCode::Tab, KeyModifiers::SHIFT);
    assert_eq!(line.key(&back_tab, commands), Step::Stay);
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
fn the_view_shows_the_colon_the_text_and_the_names_of_the_last_tab() {
    let mut line = typed("r");
    assert!(row(&line).starts_with(":r"), "{}", row(&line));
    line.key(&key(KeyCode::Tab), of(Tab::Routes));
    let shown = row(&line);
    assert!(shown.contains(":r"), "{shown}");
    assert!(shown.contains("reload  routes"), "{shown}");
}

#[test]
fn the_help_box_lists_each_command_of_the_tab_and_fits_80_columns() {
    let lines = help::lines(of(Tab::Gear));
    let text: Vec<String> = lines.iter().map(ToString::to_string).collect();
    assert!(text[0].starts_with(":delete"), "{text:?}");
    assert!(!text.iter().any(|line| line.contains(":reload")));
    let buffer = frame::buffer::drawn(80, 26, |frame| help::draw(frame, of(Tab::Weather)));
    let screen = frame::buffer::rows(&buffer).join("\n");
    assert!(screen.contains("glisr commands"), "{screen}");
    assert!(
        screen.contains(":reload     fetch again, as r does"),
        "{screen}"
    );
    assert!(screen.contains("? shows the keys."), "{screen}");
}
