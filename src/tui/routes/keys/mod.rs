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
    /// `S`: moves the track of the view into a new adventure after `y`.
    Split,
    /// `gm`: the next tile layer of the map.
    NextLayer,
    /// `ga`: shows or hides the protected areas on the map.
    ToggleAreas,
    /// `gl`: shows or hides the legend of the map colours.
    ToggleLegend,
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
    /// `a`: a new adventure, or a new link inside the links.
    Add,
    /// `R`: renames the adventure.
    Rename,
    /// `d`: the prompt for the dates of the adventure.
    Dates,
    /// `e`: the draft of the notes in the list. In the details, `e` enters the focused box, and
    /// inside the links it edits the link under the cursor.
    Edit,
    /// `D`: toggles `planned` and `done`.
    ToggleStatus,
    /// `t`: the next activity: hike, bike, fastpack.
    NextActivity,
    /// `T`: toggles a solo trip and a group trip.
    ToggleGroup,
    /// `x`: removes the adventure or its track after `y`, or the link inside the links.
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
    /// `:import`: the import of a GPX file into the adventure. No key runs it.
    Import,
    /// `i`: enters the focused box of the details. In the list, it does nothing.
    EnterBox,
    /// `=`: the tile map zooms in one level.
    ZoomIn,
    /// `-`: the tile map zooms out one level.
    ZoomOut,
    /// `0`: the tile map fits the tracks again.
    FitMap,
    Back,
    Quit,
}

/// The first key of a pair, because one key event alone cannot tell `g g` from `g m`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pending {
    /// `g g`, `g m`, `g a`, `g l`, `g p`, `g w` and `g t`.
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
            KeyCode::Char('S') => Action::Split,
            KeyCode::Char('p') => Action::PackingList,
            KeyCode::Char('a') => Action::Add,
            KeyCode::Char('R') => Action::Rename,
            KeyCode::Char('d') => Action::Dates,
            KeyCode::Char('e') => Action::Edit,
            KeyCode::Char('D') => Action::ToggleStatus,
            KeyCode::Char('t') => Action::NextActivity,
            KeyCode::Char('T') => Action::ToggleGroup,
            KeyCode::Char('x') => Action::Remove,
            KeyCode::Char('i') => Action::EnterBox,
            KeyCode::Char('r') => Action::Fetch,
            KeyCode::Char('J') => Action::MoveDown,
            KeyCode::Char('K') => Action::MoveUp,
            KeyCode::Char('B') => Action::ToggleLayout,
            KeyCode::Char('=') => Action::ZoomIn,
            KeyCode::Char('-') => Action::ZoomOut,
            KeyCode::Char('0') => Action::FitMap,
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
        (Pending::G, KeyCode::Char('l')) => Some(Action::ToggleLegend),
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
mod tests;
