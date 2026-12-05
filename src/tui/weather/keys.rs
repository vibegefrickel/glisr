//! The key map: a key event becomes an action. The app state gives the action its meaning in
//! the current pane.

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use crate::tui::{
    prefix::{self, Pair, pair},
    weather::frame,
};

/// What a key asks for, before the pane gives it a meaning.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Action {
    Up,
    Down,
    Left,
    Right,
    First,
    Last,
    HalfPageDown,
    HalfPageUp,
    Enter,
    /// `/`: starts the filter of the place list.
    Filter,
    /// `?`: opens the help screen.
    Help,
    /// `B`: the other layout for this run. The config file keeps its value.
    ToggleLayout,
    /// `Ctrl-B`: hides the place list in the minimal layout, or shows it again.
    ToggleList,
    /// `oo`: opens the place on openstreetmap.org or the forecast on open-meteo.com.
    OpenInBrowser,
    /// `a`: searches a city or takes coordinates, then adds the place.
    Add,
    /// `R`: renames the selected place.
    Rename,
    /// `x`: removes the selected place, after a `y`.
    Remove,
    /// `y`: the answer to the question in the message row.
    Yes,
    /// `s`: toggles the star of the selected place.
    Star,
    /// `J`: moves the selected place one step down in its group.
    MoveDown,
    /// `K`: moves the selected place one step up in its group.
    MoveUp,
    /// `r`: fetches all places.
    Refresh,
    Back,
    Quit,
}

/// The keys after a prefix, for the key handler and for the hint in the status bar.
pub(crate) const PREFIXES: [Pair<Action>; 2] = [
    pair("g", "g", "top", Action::First),
    pair("o", "o", "browser", Action::OpenInBrowser),
];

/// Holds the first key of a pair, because one key event alone cannot tell it.
#[derive(Debug, Default)]
pub(crate) struct KeyMap {
    pending: Option<&'static str>,
}

impl KeyMap {
    /// Drops the first key of a pair, so a key on another tab or a click cannot complete it.
    pub(crate) fn reset(&mut self) {
        *self = Self::default();
    }

    /// The prefix that waits for its second key, for the hint in the status bar.
    pub(crate) const fn pending(&self) -> Option<&'static str> {
        self.pending
    }

    /// `None` for a key without a meaning and for the first key of a pair. A second key that
    /// does not complete the pair only drops it.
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
        if let Some(prefix) = pending {
            return prefix::action(&PREFIXES, prefix, key.code);
        }
        if let Some(prefix) = prefix::start(&PREFIXES, key.code) {
            self.pending = Some(prefix);
            return None;
        }
        let action = match key.code {
            KeyCode::Char('j') | KeyCode::Down => Action::Down,
            KeyCode::Char('k') | KeyCode::Up => Action::Up,
            KeyCode::Char('h') | KeyCode::Left => Action::Left,
            KeyCode::Char('l') | KeyCode::Right => Action::Right,
            KeyCode::Char('G') | KeyCode::End => Action::Last,
            KeyCode::Home => Action::First,
            KeyCode::PageDown => Action::HalfPageDown,
            KeyCode::PageUp => Action::HalfPageUp,
            KeyCode::Enter => Action::Enter,
            KeyCode::Char('/') => Action::Filter,
            KeyCode::Char('?') => Action::Help,
            KeyCode::Char('B') => Action::ToggleLayout,
            KeyCode::Char('a') => Action::Add,
            KeyCode::Char('R') => Action::Rename,
            KeyCode::Char('x') => Action::Remove,
            KeyCode::Char('y') => Action::Yes,
            KeyCode::Char('s') => Action::Star,
            KeyCode::Char('J') => Action::MoveDown,
            KeyCode::Char('K') => Action::MoveUp,
            KeyCode::Char('r') => Action::Refresh,
            KeyCode::Esc => Action::Back,
            KeyCode::Char('q') => Action::Quit,
            _ => return None,
        };
        Some(action)
    }
}

/// `Ctrl-c` quits as well, because raw mode turns it into a plain key.
const fn control_action(code: KeyCode) -> Option<Action> {
    match code {
        KeyCode::Char('d') => Some(Action::HalfPageDown),
        KeyCode::Char('u') => Some(Action::HalfPageUp),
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
            (KeyCode::PageDown, Action::HalfPageDown),
            (KeyCode::PageUp, Action::HalfPageUp),
            (KeyCode::Enter, Action::Enter),
            (KeyCode::Char('/'), Action::Filter),
            (KeyCode::Char('?'), Action::Help),
            (KeyCode::Char('B'), Action::ToggleLayout),
            (KeyCode::Char('a'), Action::Add),
            (KeyCode::Char('R'), Action::Rename),
            (KeyCode::Char('x'), Action::Remove),
            (KeyCode::Char('y'), Action::Yes),
            (KeyCode::Char('s'), Action::Star),
            (KeyCode::Char('J'), Action::MoveDown),
            (KeyCode::Char('K'), Action::MoveUp),
            (KeyCode::Char('r'), Action::Refresh),
            (KeyCode::Esc, Action::Back),
            (KeyCode::Char('q'), Action::Quit),
        ] {
            assert_eq!(keys.action(press(code)), Some(action), "{code:?}");
        }
    }

    #[test]
    fn the_g_prefix_goes_first() {
        let mut keys = KeyMap::default();
        assert_eq!(keys.action(press(KeyCode::Char('g'))), None);
        assert_eq!(keys.pending(), Some("g"));
        assert_eq!(keys.action(press(KeyCode::Char('g'))), Some(Action::First));
        assert_eq!(keys.action(press(KeyCode::Char('f'))), None);
        assert_eq!(keys.action(press(KeyCode::Char('g'))), None);
        assert_eq!(keys.action(press(KeyCode::Char('j'))), None);
        assert_eq!(keys.action(press(KeyCode::Char('j'))), Some(Action::Down));
    }

    #[test]
    fn o_o_opens_the_browser_and_a_lone_o_waits() {
        let mut keys = KeyMap::default();
        assert_eq!(keys.action(press(KeyCode::Char('o'))), None);
        assert_eq!(keys.pending(), Some("o"));
        assert_eq!(
            keys.action(press(KeyCode::Char('o'))),
            Some(Action::OpenInBrowser)
        );
        keys.action(press(KeyCode::Char('o')));
        keys.reset();
        assert_eq!(keys.pending(), None);
    }

    #[test]
    fn another_key_after_g_drops_the_prefix() {
        let mut keys = KeyMap::default();
        assert_eq!(keys.action(press(KeyCode::Char('g'))), None);
        assert_eq!(keys.action(press(KeyCode::Char('q'))), None);
        assert_eq!(keys.pending(), None);
        assert_eq!(keys.action(press(KeyCode::Char('j'))), Some(Action::Down));
    }

    #[test]
    fn control_keys_page_and_quit() {
        let mut keys = KeyMap::default();
        assert_eq!(keys.action(control('d')), Some(Action::HalfPageDown));
        assert_eq!(keys.action(control('u')), Some(Action::HalfPageUp));
        assert_eq!(keys.action(control('c')), Some(Action::Quit));
        assert_eq!(keys.action(control('b')), Some(Action::ToggleList));
        assert_eq!(keys.action(control('x')), None);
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
