//! The keys of the Routes tab and the actions that they give.

use crossterm::event::{KeyEventKind, KeyModifiers};

use super::*;

fn press(map: &mut KeyMap, code: KeyCode, modifiers: KeyModifiers) -> Option<Action> {
    map.action(KeyEvent::new(code, modifiers), None, false)
}

/// The action of the plain keys `first` and `second`, one after the other.
fn pair_of(map: &mut KeyMap, first: char, second: char) -> Option<Action> {
    assert_eq!(
        press(map, KeyCode::Char(first), KeyModifiers::NONE),
        None,
        "{first} waits"
    );
    assert_eq!(map.pending(), Some(first.to_string().as_str()));
    press(map, KeyCode::Char(second), KeyModifiers::NONE)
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
        (KeyCode::Char('x'), Action::Remove),
        (KeyCode::Char('i'), Action::EnterBox),
        (KeyCode::Char('r'), Action::Fetch),
        (KeyCode::Char('m'), Action::MapLayer),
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
}

#[test]
fn the_keys_of_the_commands_and_of_the_old_packing_list_give_nothing() {
    let mut map = KeyMap::default();
    for character in ['M', 'S', 'T', 'p'] {
        assert_eq!(
            press(&mut map, KeyCode::Char(character), KeyModifiers::NONE),
            None,
            "{character}"
        );
    }
}

#[test]
fn g_goes_to_the_top_and_to_the_other_tabs_and_nothing_else() {
    let mut map = KeyMap::default();
    assert_eq!(pair_of(&mut map, 'g', 'g'), Some(Action::First));
    assert_eq!(pair_of(&mut map, 'g', 'p'), Some(Action::OpenList));
    assert_eq!(pair_of(&mut map, 'g', 'w'), Some(Action::OpenWeather));
    assert_eq!(pair_of(&mut map, 'g', 't'), Some(Action::OpenTransport));
    for old in ['m', 'a', 'l'] {
        assert_eq!(pair_of(&mut map, 'g', old), None, "g{old}");
    }
}

#[test]
fn o_opens_outside_glisr() {
    let mut map = KeyMap::default();
    assert_eq!(pair_of(&mut map, 'o', 'a'), Some(Action::OpenOutdooractive));
    assert_eq!(
        pair_of(&mut map, 'o', 'A'),
        Some(Action::ChangeOutdooractive)
    );
    assert_eq!(pair_of(&mut map, 'o', 'b'), Some(Action::OpenBrouter));
    assert_eq!(pair_of(&mut map, 'o', 'g'), Some(Action::OpenMaps));
    assert_eq!(pair_of(&mut map, 'o', 'o'), Some(Action::OpenOsm));
    assert_eq!(pair_of(&mut map, 'o', 'w'), Some(Action::OpenWebsite));
}

#[test]
fn inside_the_pois_and_on_the_map_with_a_popup_only_the_open_keys_of_a_poi_start_with_o() {
    let opens = |inside, popup| {
        pairs(Some(inside), popup)
            .filter(|pair| pair.key.prefix == "o")
            .map(|pair| pair.action)
            .collect::<Vec<_>>()
    };
    let poi_opens = [Action::OpenMaps, Action::OpenOsm, Action::OpenWebsite];
    assert_eq!(
        opens(DetailBox::Pois(crate::model::PoiGroup::Water), false),
        poi_opens
    );
    assert_eq!(opens(DetailBox::Map, true), poi_opens);
    assert!(opens(DetailBox::Map, false).is_empty(), "no popup, no POI");
    assert!(opens(DetailBox::Links, true).is_empty());
}

#[test]
fn z_changes_the_view_of_the_map() {
    let mut map = KeyMap::default();
    assert_eq!(pair_of(&mut map, 'z', 'm'), Some(Action::NextLayer));
    assert_eq!(pair_of(&mut map, 'z', 'a'), Some(Action::ToggleAreas));
    assert_eq!(pair_of(&mut map, 'z', 'l'), Some(Action::ToggleLegend));
    assert_eq!(pair_of(&mut map, 'z', 't'), Some(Action::ToggleTrails));
}

#[test]
fn a_second_key_that_does_not_complete_the_pair_only_drops_it() {
    let mut map = KeyMap::default();
    assert_eq!(pair_of(&mut map, 'g', 'x'), None);
    assert_eq!(map.pending(), None);
    assert_eq!(
        press(&mut map, KeyCode::Char('j'), KeyModifiers::NONE),
        Some(Action::Down)
    );
    // A Ctrl key drops the pair too, and keeps its own meaning.
    press(&mut map, KeyCode::Char('z'), KeyModifiers::NONE);
    assert_eq!(
        press(&mut map, KeyCode::Char('d'), KeyModifiers::CONTROL),
        Some(Action::HalfPageDown)
    );
    assert_eq!(map.pending(), None);
    press(&mut map, KeyCode::Char('g'), KeyModifiers::NONE);
    map.reset();
    assert_eq!(map.pending(), None);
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
    assert_eq!(map.action(release, None, false), None);
}
