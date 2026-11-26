//! The key map: a key event becomes an action. The app state gives the action its meaning in
//! the current pane.

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use crate::model::Flag;
use crate::tui::gear::frame;

/// What a key asks for, before the pane gives it a meaning.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Action {
    Up,
    Down,
    Left,
    Right,
    First,
    Last,
    /// `Tab`: the other pane.
    OtherPane,
    Enter,
    /// `/`: starts the filter of the pane.
    Filter,
    /// `?`: opens the help screen.
    Help,
    /// `B`: the other layout for this run. The config file keeps its value.
    ToggleLayout,
    /// `Ctrl-B`: hides the left pane in the minimal layout, or shows it again.
    ToggleList,
    /// `t`: the next measure of the chart.
    NextMeasure,
    /// `o`: the next order of the rows of a list.
    NextOrder,
    Back,
    Quit,
    /// `a`: adds an item, a row or a list, after the view.
    Add,
    /// `A`: adds a category of a list or a closet category.
    AddCategory,
    /// `e`: the item form or the description of a list.
    Edit,
    /// `R`: renames a list, a category or a closet category.
    Rename,
    /// `c`: moves the entry to another category through the picker.
    ChangeCategory,
    /// `M`: merges the item into another item.
    Merge,
    /// `x`: removes the entry, after a question when more goes with it.
    Remove,
    /// `s`: stars a list or takes its star.
    Star,
    /// `i`: picks the kind of a list, which gives the list its icon.
    Kind,
    /// `+`: one more of the row.
    More,
    /// `-`: one less of the row, down to 0.
    Less,
    /// `w` `C` `%` `u` `!` `$`: turns over one flag of the row.
    Toggle(Flag),
    /// `J`: moves the entry one step down.
    MoveDown,
    /// `K`: moves the entry one step up.
    MoveUp,
    /// `d d`: cuts the row into the buffer.
    Cut,
    /// `y y`: copies the row or the item into the buffer.
    Copy,
    /// `p`: puts the buffer after the cursor.
    PutAfter,
    /// `P`: puts the buffer before the cursor.
    PutBefore,
    /// `gr`: opens the adventure of the list in the Routes tab.
    OpenAdventure,
}

impl Action {
    /// `true` for the keys that change the library. The pane and the view give them a meaning.
    pub(crate) const fn edits(self) -> bool {
        matches!(
            self,
            Self::Add
                | Self::AddCategory
                | Self::Edit
                | Self::Rename
                | Self::ChangeCategory
                | Self::Merge
                | Self::Remove
                | Self::Star
                | Self::Kind
                | Self::More
                | Self::Less
                | Self::Toggle(_)
                | Self::MoveDown
                | Self::MoveUp
                | Self::Cut
                | Self::Copy
                | Self::PutAfter
                | Self::PutBefore
        )
    }

    /// `true` for the keys that need the whole order of the pane, so a filter blocks them.
    pub(crate) const fn needs_order(self) -> bool {
        matches!(
            self,
            Self::MoveDown | Self::MoveUp | Self::PutAfter | Self::PutBefore
        )
    }
}

/// Holds the first key of `g g`, `g r`, `d d` and `y y`, because one key event alone cannot tell it.
#[derive(Debug, Default)]
pub(crate) struct KeyMap {
    pending: Option<char>,
}

impl KeyMap {
    /// Drops the first key of a pair, so a key on another tab cannot complete it.
    pub(crate) fn reset(&mut self) {
        *self = Self::default();
    }

    /// `None` for a key without a meaning and for the first key of a pair.
    pub(crate) fn action(&mut self, key: KeyEvent) -> Option<Action> {
        if key.kind == KeyEventKind::Release {
            return None;
        }
        let pending = self.pending.take();
        if frame::is_list_key(&key) {
            return Some(Action::ToggleList);
        }
        if key.modifiers.contains(KeyModifiers::CONTROL) {
            return control_action(key.code);
        }
        let action = match key.code {
            KeyCode::Char('g') if pending == Some('g') => Action::First,
            KeyCode::Char('r') if pending == Some('g') => Action::OpenAdventure,
            KeyCode::Char('d') if pending == Some('d') => Action::Cut,
            KeyCode::Char('y') if pending == Some('y') => Action::Copy,
            KeyCode::Char(character @ ('g' | 'd' | 'y')) => {
                self.pending = Some(character);
                return None;
            }
            KeyCode::Char('j') | KeyCode::Down => Action::Down,
            KeyCode::Char('k') | KeyCode::Up => Action::Up,
            KeyCode::Char('h') | KeyCode::Left => Action::Left,
            KeyCode::Char('l') | KeyCode::Right => Action::Right,
            KeyCode::Char('G') | KeyCode::End => Action::Last,
            KeyCode::Home => Action::First,
            KeyCode::Tab => Action::OtherPane,
            KeyCode::Enter => Action::Enter,
            KeyCode::Char('/') => Action::Filter,
            KeyCode::Char('?') => Action::Help,
            KeyCode::Char('B') => Action::ToggleLayout,
            KeyCode::Char('t') => Action::NextMeasure,
            KeyCode::Char('o') => Action::NextOrder,
            KeyCode::Esc => Action::Back,
            KeyCode::Char('q') => Action::Quit,
            KeyCode::Char(character) => return edit_action(character),
            _ => return None,
        };
        Some(action)
    }
}

/// The edit keys. Shift is part of the character, so `A` and `%` need no modifier test.
const fn edit_action(character: char) -> Option<Action> {
    let action = match character {
        'a' => Action::Add,
        'A' => Action::AddCategory,
        'e' => Action::Edit,
        'R' => Action::Rename,
        'c' => Action::ChangeCategory,
        'M' => Action::Merge,
        'x' => Action::Remove,
        's' => Action::Star,
        'i' => Action::Kind,
        '+' => Action::More,
        '-' => Action::Less,
        'w' => Action::Toggle(Flag::Worn),
        'C' => Action::Toggle(Flag::Consumable),
        '%' => Action::Toggle(Flag::Partner),
        'u' => Action::Toggle(Flag::Undecided),
        '!' => Action::Toggle(Flag::Reweigh),
        '$' => Action::Toggle(Flag::Luxury),
        'v' => Action::Toggle(Flag::Review),
        'J' => Action::MoveDown,
        'K' => Action::MoveUp,
        'p' => Action::PutAfter,
        'P' => Action::PutBefore,
        _ => return None,
    };
    Some(action)
}

/// `Ctrl-c` quits, because raw mode turns it into a plain key.
const fn control_action(code: KeyCode) -> Option<Action> {
    match code {
        KeyCode::Char('c') => Some(Action::Quit),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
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
            (KeyCode::Char('o'), Action::NextOrder),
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
            ('M', Action::Merge),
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
        assert_eq!(keys.action(press(KeyCode::Char('g'))), Some(Action::First));
        assert_eq!(keys.action(press(KeyCode::Char('g'))), None);
        assert_eq!(keys.action(press(KeyCode::Char('j'))), Some(Action::Down));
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
    fn another_key_after_g_drops_the_prefix() {
        let mut keys = KeyMap::default();
        assert_eq!(keys.action(press(KeyCode::Char('g'))), None);
        assert_eq!(keys.action(press(KeyCode::Char('q'))), Some(Action::Quit));
        assert_eq!(keys.action(press(KeyCode::Char('g'))), None);
        assert_eq!(keys.action(control('c')), Some(Action::Quit));
        assert_eq!(keys.action(press(KeyCode::Char('g'))), None);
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
        assert_eq!(keys.action(press(KeyCode::Char('d'))), None);
        assert_eq!(keys.action(press(KeyCode::Char('g'))), None);
        assert_eq!(keys.action(press(KeyCode::Char('y'))), None);
        assert_eq!(keys.action(press(KeyCode::Char('j'))), Some(Action::Down));
        assert_eq!(keys.action(press(KeyCode::Char('d'))), None);
        assert_eq!(
            keys.action(press(KeyCode::Char('J'))),
            Some(Action::MoveDown)
        );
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
}
