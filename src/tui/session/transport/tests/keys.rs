//! The opener keys, the help and the mouse of the Transport session.

use super::*;

#[test]
fn o_d_and_o_l_open_the_sites_and_an_opener_error_shows() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages, _id) = session(&dir);
    press(&mut session, "odol");
    assert_eq!(
        opened(),
        [
            booking::BAHN_SEARCH.to_owned(),
            booking::LDE_PLANNER.to_owned()
        ]
    );
    assert!(
        session.app.status.text.contains("l.de"),
        "{}",
        session.app.status.text
    );
    session.open_url = |_| Err(io::Error::other("no browser"));
    press(&mut session, "ol");
    let error = session.app.status.error.clone().unwrap();
    assert!(error.contains("no browser"), "{error}");
}

#[test]
fn the_help_takes_the_next_key_and_q_and_ctrl_c_quit() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages, _id) = session(&dir);
    press(&mut session, "?");
    assert_eq!(session.app.mode(), Mode::Help);
    assert!(!session.on_event(&key(KeyCode::Char('q'))));
    assert_eq!(session.app.mode(), Mode::Normal);
    let mut release = KeyEvent::new(KeyCode::Char('q'), KeyModifiers::NONE);
    release.kind = KeyEventKind::Release;
    assert!(!session.on_event(&Event::Key(release)));
    assert!(!session.on_event(&key(KeyCode::Char('z'))));
    assert!(!session.on_event(&Event::FocusGained));
    press(&mut session, "s");
    session.leave();
    assert_eq!(session.app.overlay, None);
    press(&mut session, "s");
    let control_c = Event::Key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL));
    assert!(session.on_event(&control_c));
    session.on_event(&key(KeyCode::Esc));
    session.left_tab();
    assert!(session.on_event(&key(KeyCode::Char('q'))));
}

#[test]
fn a_click_reaches_the_app_and_a_click_closes_the_help() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages, _id) = session(&dir);
    session.app.layout.detail = Rect::new(40, 0, 60, 20);
    let click = Event::Mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: 45,
        row: 6,
        modifiers: KeyModifiers::NONE,
    });
    press(&mut session, "?");
    session.on_event(&click);
    assert_eq!(session.app.mode(), Mode::Normal);
    assert_eq!(session.app.pane, crate::tui::transport::app::Pane::List);
    session.on_event(&click);
    assert_eq!(session.app.pane, crate::tui::transport::app::Pane::Detail);
    press(&mut session, "s");
    session.on_event(&click);
    assert_eq!(session.app.mode(), Mode::Edit);
}
