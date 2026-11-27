//! The tab bar: `H` and `L`, the clicks on a tab, the help, a text input and the keys that each
//! tab takes for itself.

use super::*;

#[test]
fn glisr_starts_on_the_weather_tab_and_h_and_l_step_through_the_tabs() {
    let (_dir, mut session) = session();
    assert_eq!(session.bar.current, Tab::Weather);
    assert!(!session.on_event(&shift('L')));
    assert_eq!(session.bar.current, Tab::Routes);
    assert!(!session.on_event(&key(KeyCode::Char('L'))));
    assert_eq!(session.bar.current, Tab::Transport);
    session.on_event(&shift('L'));
    assert_eq!(session.bar.current, Tab::Gear);
    session.on_event(&shift('L'));
    assert_eq!(session.bar.current, Tab::Weather);
    session.on_event(&shift('H'));
    assert_eq!(session.bar.current, Tab::Gear);
}

#[test]
fn each_tab_keeps_its_selection() {
    let (_dir, mut session) = session();
    session.on_event(&shift('H'));
    session.on_event(&key(KeyCode::Char('j')));
    assert_eq!(session.gear.app.entry_cursor, 1);
    session.on_event(&shift('L'));
    session.on_event(&shift('H'));
    assert_eq!(session.bar.current, Tab::Gear);
    assert_eq!(session.gear.app.entry_cursor, 1);
}

#[test]
fn a_tab_change_drops_the_first_key_of_a_pair() {
    let (_dir, mut session) = session();
    session.on_event(&shift('H'));
    session.on_event(&key(KeyCode::Char('j')));
    session.on_event(&key(KeyCode::Char('j')));
    // `g L H g` is no `g g`, so the cursor stays. `d L H d` cuts no row the same way.
    session.on_event(&key(KeyCode::Char('g')));
    session.on_event(&shift('L'));
    session.on_event(&shift('H'));
    session.on_event(&key(KeyCode::Char('g')));
    assert_eq!(session.gear.app.entry_cursor, 2);
    session.on_event(&key(KeyCode::Char('g')));
    assert_eq!(session.gear.app.entry_cursor, 0);
}

#[test]
fn the_help_closes_on_any_key_and_keeps_the_tab() {
    let (_dir, mut session) = session();
    for tab in [Tab::Weather, Tab::Gear] {
        session.bar.current = tab;
        for closing in [key(KeyCode::Char('z')), shift('L'), key(KeyCode::Tab)] {
            session.on_event(&key(KeyCode::Char('?')));
            assert!(session.weather.app.waits_for_a_key() || session.gear.app.waits_for_a_key());
            session.on_event(&closing);
            assert!(!session.weather.app.waits_for_a_key());
            assert!(!session.gear.app.waits_for_a_key());
            assert_eq!(session.bar.current, tab);
        }
    }
}

#[test]
fn a_text_input_keeps_h_and_l() {
    let (_dir, mut session) = session();
    session.on_event(&key(KeyCode::Char('/')));
    session.on_event(&shift('L'));
    assert_eq!(session.bar.current, Tab::Weather);
    assert_eq!(session.weather.app.filter.text(), "L");
    session.on_event(&key(KeyCode::Esc));
    session.on_event(&shift('H'));
    session.on_event(&key(KeyCode::Char('/')));
    session.on_event(&shift('H'));
    assert_eq!(session.bar.current, Tab::Gear);
    assert_eq!(session.gear.app.entry_filter.text(), "H");
}

#[test]
fn ctrl_h_and_a_release_change_no_tab() {
    let (_dir, mut session) = session();
    session.on_event(&Event::Key(KeyEvent::new(
        KeyCode::Char('H'),
        KeyModifiers::CONTROL,
    )));
    let mut release = KeyEvent::new(KeyCode::Char('L'), KeyModifiers::SHIFT);
    release.kind = KeyEventKind::Release;
    session.on_event(&Event::Key(release));
    assert_eq!(session.bar.current, Tab::Weather);
}

#[test]
fn a_click_on_a_tab_selects_it() {
    let (_dir, mut session) = session();
    let screen = drawn(&mut session);
    assert!(
        screen.contains("Weather  Routes  Transport  Gear"),
        "{screen}"
    );
    assert_eq!(session.bar.areas.len(), 4);
    let gear = session.bar.areas[3];
    assert!(!session.on_event(&click(gear.x, gear.y)));
    assert_eq!(session.bar.current, Tab::Gear);
    let screen = drawn(&mut session);
    assert!(screen.contains("Bavarian Forest"), "{screen}");
    let routes = session.bar.areas[1];
    session.on_event(&click(routes.x + 1, routes.y));
    assert_eq!(session.bar.current, Tab::Routes);
    let screen = drawn(&mut session);
    assert!(screen.contains("No adventures yet."), "{screen}");
    let transport = session.bar.areas[2];
    session.on_event(&click(transport.x + 1, transport.y));
    let screen = drawn(&mut session);
    assert!(screen.contains("transitous.org/sources"), "{screen}");
}

#[test]
fn the_routes_tab_takes_its_keys_and_its_filter_keeps_h_and_l() {
    let (_dir, mut session) = session();
    session.on_event(&shift('L'));
    assert_eq!(session.bar.current, Tab::Routes);
    let text = drawn(&mut session);
    assert!(text.contains("Adventures"), "{text}");
    assert!(text.contains("No adventures yet."), "{text}");
    session.on_event(&key(KeyCode::Char('/')));
    session.on_event(&shift('L'));
    assert_eq!(session.bar.current, Tab::Routes);
    assert_eq!(session.routes.app.filter.text(), "L");
    session.on_event(&key(KeyCode::Esc));
    session.on_event(&key(KeyCode::Char('g')));
    session.on_event(&shift('L'));
    session.on_event(&shift('H'));
    assert!(session.on_event(&key(KeyCode::Char('q'))));
}

#[test]
fn the_transport_tab_takes_its_keys_and_quits_with_q() {
    let (_dir, mut session) = session();
    session.on_event(&shift('L'));
    session.on_event(&shift('L'));
    assert_eq!(session.bar.current, Tab::Transport);
    let screen = drawn(&mut session);
    assert!(screen.contains("No adventures yet."), "{screen}");
    assert!(!session.on_event(&key(KeyCode::Char('j'))));
    session.on_event(&key(KeyCode::Char('?')));
    session.on_event(&shift('L'));
    assert_eq!(session.bar.current, Tab::Transport);
    session.on_event(&key(KeyCode::Esc));
    assert!(!session.on_event(&mouse(MouseEventKind::ScrollDown)));
    let mut release = KeyEvent::new(KeyCode::Char('q'), KeyModifiers::NONE);
    release.kind = KeyEventKind::Release;
    assert!(!session.on_event(&Event::Key(release)));
    assert!(session.on_event(&key(KeyCode::Char('q'))));
    let control_c = Event::Key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL));
    assert!(session.on_event(&control_c));
}
