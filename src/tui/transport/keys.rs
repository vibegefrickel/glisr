//! The keys of the Transport tab and the pairs `g g`, `g p`, `g r`, `o d` and `o l`.

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use crate::tui::frame;

/// What a key means in the Transport tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Action {
    Down,
    Up,
    /// `h`: the focus goes to the list.
    Left,
    /// `l`: the focus goes to the right pane.
    Right,
    First,
    Last,
    /// Enter: the search takes the keys, the right pane takes the focus, or a result saves.
    Enter,
    /// `Tab`: the other pane.
    NextPane,
    /// `s`: the search takes the keys.
    EditSearch,
    /// `a`: saves the result under the cursor as a transport.
    Save,
    /// `x`: the removal of the selected transport with both ways after `y`.
    Remove,
    /// `R`: the search of the way back of the selected transport.
    SearchBack,
    /// `A`: links the selected transport to an adventure, or drops its link.
    Attach,
    /// `g r`: the adventure of the transport in the Routes tab.
    OpenRoutes,
    /// `g p`: the packing list of the adventure of the transport in the Gear tab.
    OpenList,
    /// `o d`: bahn.de with the result or the transport.
    OpenBahn,
    /// `o l`: the trip planner of l.de.
    OpenLde,
    ToggleLayout,
    ToggleList,
    Help,
    Back,
    Quit,
}

/// The first key of a pair.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pending {
    /// `g g`, `g p` and `g r`.
    G,
    /// `o d` and `o l`.
    O,
}

/// Holds the first key of a pair.
#[derive(Debug, Default)]
pub(crate) struct KeyMap {
    pending: Option<Pending>,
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
            return (key.code == KeyCode::Char('c')).then_some(Action::Quit);
        }
        if let Some(action) = pending.and_then(|pending| pair_action(pending, key.code)) {
            return Some(action);
        }
        let action = match key.code {
            KeyCode::Char('g') => {
                self.pending = Some(Pending::G);
                return None;
            }
            KeyCode::Char('o') => {
                self.pending = Some(Pending::O);
                return None;
            }
            KeyCode::Char('j') | KeyCode::Down => Action::Down,
            KeyCode::Char('k') | KeyCode::Up => Action::Up,
            KeyCode::Char('h') | KeyCode::Left => Action::Left,
            KeyCode::Char('l') | KeyCode::Right => Action::Right,
            KeyCode::Char('G') | KeyCode::End => Action::Last,
            KeyCode::Home => Action::First,
            KeyCode::Enter => Action::Enter,
            KeyCode::Tab | KeyCode::BackTab => Action::NextPane,
            KeyCode::Char('s') => Action::EditSearch,
            KeyCode::Char('a') => Action::Save,
            KeyCode::Char('x') => Action::Remove,
            KeyCode::Char('A') => Action::Attach,
            KeyCode::Char('R') => Action::SearchBack,
            KeyCode::Char('B') => Action::ToggleLayout,
            KeyCode::Char('?') => Action::Help,
            KeyCode::Esc => Action::Back,
            KeyCode::Char('q') => Action::Quit,
            _ => return None,
        };
        Some(action)
    }
}

/// The second key of a pair. A second key without a meaning in the pair keeps its own meaning.
const fn pair_action(pending: Pending, code: KeyCode) -> Option<Action> {
    match (pending, code) {
        (Pending::G, KeyCode::Char('g')) => Some(Action::First),
        (Pending::G, KeyCode::Char('r')) => Some(Action::OpenRoutes),
        (Pending::G, KeyCode::Char('p')) => Some(Action::OpenList),
        (Pending::O, KeyCode::Char('d')) => Some(Action::OpenBahn),
        (Pending::O, KeyCode::Char('l')) => Some(Action::OpenLde),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(map: &mut KeyMap, code: KeyCode, modifiers: KeyModifiers) -> Option<Action> {
        map.action(KeyEvent::new(code, modifiers))
    }

    fn plain(map: &mut KeyMap, character: char) -> Option<Action> {
        press(map, KeyCode::Char(character), KeyModifiers::NONE)
    }

    #[test]
    fn the_keys_give_their_actions() {
        let mut map = KeyMap::default();
        let cases = [
            (KeyCode::Char('j'), Action::Down),
            (KeyCode::Up, Action::Up),
            (KeyCode::Char('h'), Action::Left),
            (KeyCode::Right, Action::Right),
            (KeyCode::Char('G'), Action::Last),
            (KeyCode::Home, Action::First),
            (KeyCode::Enter, Action::Enter),
            (KeyCode::Tab, Action::NextPane),
            (KeyCode::BackTab, Action::NextPane),
            (KeyCode::Char('s'), Action::EditSearch),
            (KeyCode::Char('a'), Action::Save),
            (KeyCode::Char('x'), Action::Remove),
            (KeyCode::Char('A'), Action::Attach),
            (KeyCode::Char('R'), Action::SearchBack),
            (KeyCode::Char('B'), Action::ToggleLayout),
            (KeyCode::Char('?'), Action::Help),
            (KeyCode::Esc, Action::Back),
            (KeyCode::Char('q'), Action::Quit),
        ];
        for (code, action) in cases {
            assert_eq!(
                press(&mut map, code, KeyModifiers::NONE),
                Some(action),
                "{code:?}"
            );
        }
        assert_eq!(plain(&mut map, 'z'), None);
    }

    #[test]
    fn the_pairs_give_their_actions_and_another_second_key_keeps_its_meaning() {
        let mut map = KeyMap::default();
        for (first, second, action) in [
            ('g', 'g', Action::First),
            ('g', 'r', Action::OpenRoutes),
            ('g', 'p', Action::OpenList),
            ('o', 'd', Action::OpenBahn),
            ('o', 'l', Action::OpenLde),
        ] {
            assert_eq!(plain(&mut map, first), None);
            assert_eq!(plain(&mut map, second), Some(action));
        }
        assert_eq!(plain(&mut map, 'o'), None);
        assert_eq!(plain(&mut map, 'j'), Some(Action::Down));
        assert_eq!(plain(&mut map, 'g'), None);
        map.reset();
        assert_eq!(plain(&mut map, 'r'), None);
    }

    #[test]
    fn the_control_keys_and_a_release() {
        let mut map = KeyMap::default();
        let control = KeyModifiers::CONTROL;
        assert_eq!(
            press(&mut map, KeyCode::Char('c'), control),
            Some(Action::Quit)
        );
        assert_eq!(
            press(&mut map, KeyCode::Char('b'), control),
            Some(Action::ToggleList)
        );
        assert_eq!(press(&mut map, KeyCode::Char('d'), control), None);
        let mut release = KeyEvent::new(KeyCode::Char('q'), KeyModifiers::NONE);
        release.kind = KeyEventKind::Release;
        assert_eq!(map.action(release), None);
    }
}
