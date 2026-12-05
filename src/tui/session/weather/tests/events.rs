//! The keys, the mouse, the redraw decision and the browser.

use super::*;
use crate::tui::weather::app::{Mode, Pane, tests::places};

#[test]
fn the_cache_shows_at_once_and_a_bad_cache_file_is_left_out() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::below(dir.path());
    let good = fixture_place();
    let bad = place("Talheim", Some("Example Region"), 48.771, 9.882);
    let forecast = crate::tui::weather::app::tests::forecast(3);
    cache::write(&paths, &good.id(), &forecast).unwrap();
    std::fs::write(paths.forecast_dir().join(format!("{}.json", bad.id())), "{").unwrap();
    let (session, _messages) = wired(dir.path(), vec![good.clone(), bad.clone()]);
    assert_eq!(session.app.forecast(&good), Some(&forecast));
    assert_eq!(session.app.forecast(&bad), None);
}

#[test]
fn keys_move_the_app_and_q_quits() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = wired(dir.path(), places());
    assert!(!session.on_event(&key(KeyCode::Char('j'))));
    assert_eq!(session.app.place_cursor, 1);
    assert!(!session.on_event(&key(KeyCode::Char('l'))));
    assert_eq!(session.app.pane, Pane::Weather);
    assert!(!session.on_event(&key(KeyCode::Char('z'))));
    let mut release = KeyEvent::new(KeyCode::Char('q'), KeyModifiers::NONE);
    release.kind = KeyEventKind::Release;
    assert!(!session.on_event(&Event::Key(release)));
    assert!(session.on_event(&key(KeyCode::Char('q'))));
}

#[test]
fn ctrl_c_quits_also_in_the_filter() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = wired(dir.path(), places());
    session.on_event(&key(KeyCode::Char('/')));
    assert_eq!(session.app.mode(), Mode::Filter);
    assert!(!session.on_event(&key(KeyCode::Char('q'))), "q types");
    assert_eq!(session.app.filter.text(), "q");
    let control_c = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
    assert!(session.on_event(&Event::Key(control_c)));
}

#[test]
fn a_key_clears_the_error_and_the_notice() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = wired(dir.path(), places());
    session.app.status.error = Some("no network".to_owned());
    session.on_event(&key(KeyCode::Char('j')));
    assert_eq!(session.app.status.error, None);
    session.app.status.text = "opened".to_owned();
    session.on_event(&mouse(MouseEventKind::ScrollDown));
    assert!(session.app.status.text.is_empty());
}

#[test]
fn o_o_hands_the_url_to_the_browser_and_reports_it() {
    let dir = tempfile::tempdir().unwrap();
    let log = dir.path().join("arguments");
    let (mut session, _messages) = wired(dir.path(), places());
    session.open_program = script(
        dir.path(),
        "open",
        &format!("echo \"$2\" > {}", log.display()),
    );
    session.on_event(&key(KeyCode::Char('o')));
    assert!(!log.exists(), "a lone o waits");
    session.on_event(&key(KeyCode::Char('o')));
    let url = std::fs::read_to_string(&log).unwrap();
    assert!(url.starts_with("https://www.openstreetmap.org/"), "{url}");
    assert_eq!(
        session.app.status.text,
        format!("opened {}", url.trim_end())
    );
    session.open_program = script(dir.path(), "open", "exit 1");
    session.on_event(&key(KeyCode::Char('o')));
    session.on_event(&key(KeyCode::Char('o')));
    let error = session.app.status.error.clone().unwrap();
    assert!(error.contains("exited with status 1"), "{error}");
    session.open_program = dir.path().join("none").display().to_string();
    session.on_event(&key(KeyCode::Char('o')));
    session.on_event(&key(KeyCode::Char('o')));
    let error = session.app.status.error.clone().unwrap();
    assert!(error.starts_with("start "), "{error}");
}
