//! The key map: the vim keys and the arrows, the edit keys, the pending keys of `g`, `d` and `y`,
//! and the keys that do nothing.

use crossterm::event::{KeyEventKind, KeyModifiers};

use super::*;

fn press(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

fn control(character: char) -> KeyEvent {
    KeyEvent::new(KeyCode::Char(character), KeyModifiers::CONTROL)
}

#[test]
fn vim_keys_and_arrows_map_to_the_same_action() {
    let mut keys = KeyMap::default();
    for (code, action) in [
        (KeyCode::Char('j'), Action::Down),
        (KeyCode::Down, Action::Down),
        (KeyCode::Char('k'), Action::Up),
        (KeyCode::Up, Action::Up),
        (KeyCode::Char('h'), Action::Left),
        (KeyCode::Left, Action::Left),
        (KeyCode::Char('l'), Action::Right),
        (KeyCode::Right, Action::Right),
        (KeyCode::Char('G'), Action::Last),
        (KeyCode::End, Action::Last),
        (KeyCode::Home, Action::First),
        (KeyCode::Tab, Action::OtherPane),
        (KeyCode::Enter, Action::Enter),
        (KeyCode::Char('/'), Action::Filter),
        (KeyCode::Char('?'), Action::Help),
        (KeyCode::Char('B'), Action::ToggleLayout),
        (KeyCode::Char('t'), Action::NextMeasure),
        (KeyCode::Esc, Action::Back),
        (KeyCode::Char('q'), Action::Quit),
    ] {
        assert_eq!(keys.action(press(code)), Some(action), "{code:?}");
    }
}

#[test]
fn the_edit_keys_map_to_their_actions() {
    let mut keys = KeyMap::default();
    for (character, action) in [
        ('a', Action::Add),
        ('A', Action::AddCategory),
        ('e', Action::Edit),
        ('R', Action::Rename),
        ('c', Action::ChangeCategory),
        ('x', Action::Remove),
        ('s', Action::Star),
        ('i', Action::Kind),
        ('+', Action::More),
        ('-', Action::Less),
        ('w', Action::Toggle(Flag::Worn)),
        ('C', Action::Toggle(Flag::Consumable)),
        ('%', Action::Toggle(Flag::Partner)),
        ('u', Action::Toggle(Flag::Undecided)),
        ('!', Action::Toggle(Flag::Reweigh)),
        ('$', Action::Toggle(Flag::Luxury)),
        ('v', Action::Toggle(Flag::Review)),
        (' ', Action::Pack),
        ('U', Action::Unpack),
        ('J', Action::MoveDown),
        ('K', Action::MoveUp),
        ('p', Action::PutAfter),
        ('P', Action::PutBefore),
    ] {
        let shifted = KeyEvent::new(KeyCode::Char(character), KeyModifiers::SHIFT);
        assert_eq!(keys.action(shifted), Some(action), "{character}");
        assert!(action.edits(), "{character}");
    }
    assert!(!Action::Down.edits());
}

#[test]
fn the_g_prefix_goes_to_the_first_entry() {
    let mut keys = KeyMap::default();
    assert_eq!(keys.action(press(KeyCode::Char('g'))), None);
    assert_eq!(keys.pending(), Some("g"));
    assert_eq!(keys.action(press(KeyCode::Char('g'))), Some(Action::First));
    assert_eq!(keys.pending(), None);
    assert_eq!(keys.action(press(KeyCode::Char('j'))), Some(Action::Down));
}

#[test]
fn z_o_gives_the_next_order_and_the_old_keys_give_nothing() {
    let mut keys = KeyMap::default();
    assert_eq!(keys.action(press(KeyCode::Char('z'))), None);
    assert_eq!(
        keys.action(press(KeyCode::Char('o'))),
        Some(Action::NextOrder)
    );
    for old in ['o', 'M', 'T'] {
        assert_eq!(keys.action(press(KeyCode::Char(old))), None, "{old}");
    }
}

#[test]
fn g_r_opens_the_adventure_and_a_lone_r_keeps_its_edit() {
    let mut keys = KeyMap::default();
    assert_eq!(keys.action(press(KeyCode::Char('g'))), None);
    assert_eq!(
        keys.action(press(KeyCode::Char('r'))),
        Some(Action::OpenAdventure)
    );
    assert!(!Action::OpenAdventure.edits());
    assert_ne!(
        keys.action(press(KeyCode::Char('r'))),
        Some(Action::OpenAdventure)
    );
}

#[test]
fn another_key_after_g_only_drops_the_prefix() {
    let mut keys = KeyMap::default();
    assert_eq!(keys.action(press(KeyCode::Char('g'))), None);
    assert_eq!(keys.action(press(KeyCode::Char('q'))), None);
    assert_eq!(keys.pending(), None);
    assert_eq!(keys.action(press(KeyCode::Char('g'))), None);
    assert_eq!(keys.action(control('c')), Some(Action::Quit));
    assert_eq!(keys.action(press(KeyCode::Char('g'))), None);
    keys.reset();
    assert_eq!(keys.pending(), None);
}

#[test]
fn d_d_cuts_and_y_y_copies() {
    let mut keys = KeyMap::default();
    assert_eq!(keys.action(press(KeyCode::Char('d'))), None);
    assert_eq!(keys.action(press(KeyCode::Char('d'))), Some(Action::Cut));
    assert_eq!(keys.action(press(KeyCode::Char('y'))), None);
    assert_eq!(keys.action(press(KeyCode::Char('y'))), Some(Action::Copy));
    assert!(Action::Cut.edits() && Action::Copy.edits());
    assert!(!Action::Cut.needs_order() && !Action::Copy.needs_order());
    assert!(Action::MoveDown.needs_order() && Action::PutBefore.needs_order());
}

#[test]
fn a_pending_key_drops_after_another_key() {
    let mut keys = KeyMap::default();
    assert_eq!(keys.action(press(KeyCode::Char('d'))), None);
    assert_eq!(keys.action(press(KeyCode::Char('y'))), None);
    assert_eq!(keys.pending(), None);
    assert_eq!(keys.action(press(KeyCode::Char('y'))), None);
    assert_eq!(keys.action(press(KeyCode::Char('J'))), None);
    assert_eq!(keys.action(press(KeyCode::Char('j'))), Some(Action::Down));
    assert_eq!(keys.action(press(KeyCode::Char('d'))), None);
    assert_eq!(keys.action(press(KeyCode::Char('d'))), Some(Action::Cut));
}

#[test]
fn control_c_quits_and_other_control_keys_do_nothing() {
    let mut keys = KeyMap::default();
    assert_eq!(keys.action(control('c')), Some(Action::Quit));
    assert_eq!(keys.action(control('b')), Some(Action::ToggleList));
    assert_eq!(keys.action(control('d')), None);
}

#[test]
fn an_unknown_key_and_a_release_do_nothing() {
    let mut keys = KeyMap::default();
    assert_eq!(keys.action(press(KeyCode::Char('z'))), None);
    let mut release = press(KeyCode::Char('q'));
    release.kind = KeyEventKind::Release;
    assert_eq!(keys.action(release), None);
}
