//! The key map of the Routes tab: a key event becomes an action. The app state gives the action
//! its meaning in the current pane.

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use crate::tui::frame;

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
    /// Enter: the details of the selected adventure take the focus.
    Enter,
    /// `/`: starts the filter of the adventures.
    Filter,
    /// `?`: opens the help screen.
    Help,
    /// `B`: the other layout for this run. The config file keeps its value.
    ToggleLayout,
    /// `Ctrl-B`: hides the list of the adventures, or shows it again.
    ToggleList,
    /// `Tab`: the next view of the tracks: both, planned, tracked.
    NextView,
    /// `M`: merges the selected adventure into another one.
    Merge,
    /// `gm`: the next tile layer of the map.
    NextLayer,
    /// `ga`: shows or hides the protected areas on the map.
    ToggleAreas,
    /// `r`: fetches the protected areas and the POIs of the track of the view again.
    Fetch,
    /// `p`: the picker of the packing list of the adventure.
    PackingList,
    /// `gp`: opens the packing list in the Gear tab.
    OpenList,
    /// `gw`: opens the start point in the Weather tab.
    OpenWeather,
    /// `gt`: opens the adventure in the Transport tab.
    OpenTransport,
    /// `a`: a new adventure, or a new link on a link line.
    Add,
    /// `R`: renames the adventure.
    Rename,
    /// `d`: the prompt for the dates of the adventure.
    Dates,
    /// `e`: the draft of the notes, or the prompt of the link on a link line.
    Edit,
    /// `D`: toggles `planned` and `done`.
    ToggleStatus,
    /// `x`: removes the adventure, its track or the link after `y`.
    Remove,
    /// `J`: moves the link one step down.
    MoveDown,
    /// `K`: moves the link one step up.
    MoveUp,
    /// `oa`: opens the page of the tour on Outdooractive.
    OpenOutdooractive,
    /// `oA`: the prompt with the stored page on Outdooractive, to change or remove it.
    ChangeOutdooractive,
    /// `ob`: opens brouter-web.
    OpenBrouter,
    /// `og`: opens the POI under the cursor in Google Maps.
    OpenMaps,
    /// `i`: the import of a GPX file into the adventure.
    Import,
    Back,
    Quit,
}

/// The first key of a pair, because one key event alone cannot tell `g g` from `g m`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pending {
    /// `g g`, `g m`, `g a`, `g p`, `g w` and `g t`.
    G,
    /// `o a`, `o A` and `o b`.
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

    /// `None` for a key without a meaning and for the first `g`.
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
            KeyCode::PageDown => Action::HalfPageDown,
            KeyCode::PageUp => Action::HalfPageUp,
            KeyCode::Enter => Action::Enter,
            KeyCode::Tab => Action::NextView,
            KeyCode::Char('/') => Action::Filter,
            KeyCode::Char('?') => Action::Help,
            KeyCode::Char('M') => Action::Merge,
            KeyCode::Char('p') => Action::PackingList,
            KeyCode::Char('a') => Action::Add,
            KeyCode::Char('R') => Action::Rename,
            KeyCode::Char('d') => Action::Dates,
            KeyCode::Char('e') => Action::Edit,
            KeyCode::Char('D') => Action::ToggleStatus,
            KeyCode::Char('x') => Action::Remove,
            KeyCode::Char('i') => Action::Import,
            KeyCode::Char('r') => Action::Fetch,
            KeyCode::Char('J') => Action::MoveDown,
            KeyCode::Char('K') => Action::MoveUp,
            KeyCode::Char('B') => Action::ToggleLayout,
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
        (Pending::G, KeyCode::Char('m')) => Some(Action::NextLayer),
        (Pending::G, KeyCode::Char('a')) => Some(Action::ToggleAreas),
        (Pending::G, KeyCode::Char('p')) => Some(Action::OpenList),
        (Pending::G, KeyCode::Char('w')) => Some(Action::OpenWeather),
        (Pending::G, KeyCode::Char('t')) => Some(Action::OpenTransport),
        (Pending::O, KeyCode::Char('a')) => Some(Action::OpenOutdooractive),
        (Pending::O, KeyCode::Char('A')) => Some(Action::ChangeOutdooractive),
        (Pending::O, KeyCode::Char('b')) => Some(Action::OpenBrouter),
        (Pending::O, KeyCode::Char('g')) => Some(Action::OpenMaps),
        _ => None,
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
            (KeyCode::Char('x'), Action::Remove),
            (KeyCode::Char('i'), Action::Import),
            (KeyCode::Char('r'), Action::Fetch),
            (KeyCode::Char('J'), Action::MoveDown),
            (KeyCode::Char('K'), Action::MoveUp),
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
}
