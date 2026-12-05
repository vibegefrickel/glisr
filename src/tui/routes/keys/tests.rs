//! The keys of the Routes tab and the actions that they give.

use super::*;

fn press(map: &mut KeyMap, code: KeyCode, modifiers: KeyModifiers) -> Option<Action> {
    map.action(KeyEvent::new(code, modifiers))
}

#[test]
fn the_keys_give_their_actions() {
    let mut map = KeyMap::default();
    for (code, action) in [
        (KeyCode::Char('j'), Action::Down),
        (KeyCode::Up, Action::Up),
        (KeyCode::Char('h'), Action::Left),
        (KeyCode::Char('l'), Action::Right),
        (KeyCode::Char('G'), Action::Last),
        (KeyCode::Home, Action::First),
        (KeyCode::PageDown, Action::HalfPageDown),
        (KeyCode::PageUp, Action::HalfPageUp),
        (KeyCode::Enter, Action::Enter),
        (KeyCode::Tab, Action::NextView),
        (KeyCode::Char('/'), Action::Filter),
        (KeyCode::Char('?'), Action::Help),
        (KeyCode::Char('B'), Action::ToggleLayout),
        (KeyCode::Esc, Action::Back),
        (KeyCode::Char('q'), Action::Quit),
        (KeyCode::Char('a'), Action::Add),
        (KeyCode::Char('R'), Action::Rename),
        (KeyCode::Char('d'), Action::Dates),
        (KeyCode::Char('e'), Action::Edit),
        (KeyCode::Char('D'), Action::ToggleStatus),
        (KeyCode::Char('t'), Action::NextActivity),
        (KeyCode::Char('T'), Action::ToggleGroup),
        (KeyCode::Char('x'), Action::Remove),
        (KeyCode::Char('S'), Action::Split),
        (KeyCode::Char('M'), Action::Merge),
        (KeyCode::Char('i'), Action::EnterBox),
        (KeyCode::Char('r'), Action::Fetch),
        (KeyCode::Char('J'), Action::MoveDown),
        (KeyCode::Char('K'), Action::MoveUp),
        (KeyCode::Char('='), Action::ZoomIn),
        (KeyCode::Char('-'), Action::ZoomOut),
        (KeyCode::Char('0'), Action::FitMap),
    ] {
        assert_eq!(
            press(&mut map, code, KeyModifiers::NONE),
            Some(action),
            "{code:?}"
        );
    }
    assert_eq!(
        press(&mut map, KeyCode::Char('z'), KeyModifiers::NONE),
        None
    );
}

#[test]
fn g_g_goes_to_the_first_entry_and_a_reset_drops_the_first_g() {
    let mut map = KeyMap::default();
    assert_eq!(
        press(&mut map, KeyCode::Char('g'), KeyModifiers::NONE),
        None
    );
    assert_eq!(
        press(&mut map, KeyCode::Char('g'), KeyModifiers::NONE),
        Some(Action::First)
    );
    press(&mut map, KeyCode::Char('g'), KeyModifiers::NONE);
    map.reset();
    assert_eq!(
        press(&mut map, KeyCode::Char('g'), KeyModifiers::NONE),
        None
    );
}

#[test]
fn g_m_gives_the_next_layer_and_a_lone_m_gives_nothing() {
    let mut map = KeyMap::default();
    press(&mut map, KeyCode::Char('g'), KeyModifiers::NONE);
    assert_eq!(
        press(&mut map, KeyCode::Char('m'), KeyModifiers::NONE),
        Some(Action::NextLayer)
    );
    assert_eq!(
        press(&mut map, KeyCode::Char('m'), KeyModifiers::NONE),
        None
    );
}

#[test]
fn g_a_toggles_the_areas_and_a_lone_a_adds() {
    let mut map = KeyMap::default();
    press(&mut map, KeyCode::Char('g'), KeyModifiers::NONE);
    assert_eq!(
        press(&mut map, KeyCode::Char('a'), KeyModifiers::NONE),
        Some(Action::ToggleAreas)
    );
    assert_eq!(
        press(&mut map, KeyCode::Char('a'), KeyModifiers::NONE),
        Some(Action::Add)
    );
}

#[test]
fn g_p_g_w_and_g_t_open_the_other_tabs_and_a_lone_p_opens_the_picker() {
    let mut map = KeyMap::default();
    press(&mut map, KeyCode::Char('g'), KeyModifiers::NONE);
    assert_eq!(
        press(&mut map, KeyCode::Char('p'), KeyModifiers::NONE),
        Some(Action::OpenList)
    );
    press(&mut map, KeyCode::Char('g'), KeyModifiers::NONE);
    assert_eq!(
        press(&mut map, KeyCode::Char('w'), KeyModifiers::NONE),
        Some(Action::OpenWeather)
    );
    press(&mut map, KeyCode::Char('g'), KeyModifiers::NONE);
    assert_eq!(
        press(&mut map, KeyCode::Char('t'), KeyModifiers::NONE),
        Some(Action::OpenTransport)
    );
    assert_eq!(
        press(&mut map, KeyCode::Char('p'), KeyModifiers::NONE),
        Some(Action::PackingList)
    );
    assert_eq!(
        press(&mut map, KeyCode::Char('w'), KeyModifiers::NONE),
        None
    );
}

#[test]
fn o_a_o_capital_a_o_b_and_o_g_open_the_planners_and_another_second_key_keeps_its_meaning() {
    let mut map = KeyMap::default();
    assert_eq!(
        press(&mut map, KeyCode::Char('o'), KeyModifiers::NONE),
        None
    );
    assert_eq!(
        press(&mut map, KeyCode::Char('a'), KeyModifiers::NONE),
        Some(Action::OpenOutdooractive)
    );
    press(&mut map, KeyCode::Char('o'), KeyModifiers::NONE);
    assert_eq!(
        press(&mut map, KeyCode::Char('A'), KeyModifiers::SHIFT),
        Some(Action::ChangeOutdooractive)
    );
    press(&mut map, KeyCode::Char('o'), KeyModifiers::NONE);
    assert_eq!(
        press(&mut map, KeyCode::Char('b'), KeyModifiers::NONE),
        Some(Action::OpenBrouter)
    );
    press(&mut map, KeyCode::Char('o'), KeyModifiers::NONE);
    assert_eq!(
        press(&mut map, KeyCode::Char('g'), KeyModifiers::NONE),
        Some(Action::OpenMaps)
    );
    press(&mut map, KeyCode::Char('o'), KeyModifiers::NONE);
    assert_eq!(
        press(&mut map, KeyCode::Char('j'), KeyModifiers::NONE),
        Some(Action::Down)
    );
    assert_eq!(
        press(&mut map, KeyCode::Char('a'), KeyModifiers::NONE),
        Some(Action::Add)
    );
}

#[test]
fn the_control_keys_and_a_release() {
    let mut map = KeyMap::default();
    assert_eq!(
        press(&mut map, KeyCode::Char('d'), KeyModifiers::CONTROL),
        Some(Action::HalfPageDown)
    );
    assert_eq!(
        press(&mut map, KeyCode::Char('u'), KeyModifiers::CONTROL),
        Some(Action::HalfPageUp)
    );
    assert_eq!(
        press(&mut map, KeyCode::Char('c'), KeyModifiers::CONTROL),
        Some(Action::Quit)
    );
    assert_eq!(
        press(&mut map, KeyCode::Char('x'), KeyModifiers::CONTROL),
        None
    );
    assert_eq!(
        press(&mut map, KeyCode::Char('b'), KeyModifiers::CONTROL),
        Some(Action::ToggleList)
    );
    let mut release = KeyEvent::new(KeyCode::Char('j'), KeyModifiers::NONE);
    release.kind = KeyEventKind::Release;
    assert_eq!(map.action(release), None);
}

#[test]
fn g_l_toggles_the_legend() {
    let mut map = KeyMap::default();
    press(&mut map, KeyCode::Char('g'), KeyModifiers::NONE);
    assert_eq!(
        press(&mut map, KeyCode::Char('l'), KeyModifiers::NONE),
        Some(Action::ToggleLegend)
    );
    assert_eq!(
        press(&mut map, KeyCode::Char('l'), KeyModifiers::NONE),
        Some(Action::Right)
    );
}
