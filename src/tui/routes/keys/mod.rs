//! The key map of the Routes tab: a key event becomes an action. The app state gives the action
//! its meaning in the current pane.

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use crate::tui::{
    frame,
    prefix::{self, Pair, pair},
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
    /// `:merge`: merges the selected adventure into another one. No key runs it.
    Merge,
    /// `:split`: moves the track of the view into a new adventure after `y`. No key runs it.
    Split,
    /// `zm`: the next tile layer of the map.
    NextLayer,
    /// `m`: the next tile layer, only inside the Map box.
    MapLayer,
    /// `za`: shows or hides the protected areas on the map.
    ToggleAreas,
    /// `zl`: shows or hides the legend of the map colours.
    ToggleLegend,
    /// `r`: fetches the protected areas and the POIs of the track of the view again, only in the
    /// boxes of the POIs and of the areas.
    Fetch,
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
    /// `:group`: toggles a solo trip and a group trip. No key runs it.
    ToggleGroup,
    /// `x`: removes the adventure or its track after `y` in the list, or the link in the Links box.
    Remove,
    /// `J`: moves the link one step down, in the Links box.
    MoveDown,
    /// `K`: moves the link one step up, in the Links box.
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
    /// `=`: the tile map zooms in one level, in the Map box.
    ZoomIn,
    /// `-`: the tile map zooms out one level, in the Map box.
    ZoomOut,
    /// `0`: the tile map fits the tracks again, in the Map box.
    FitMap,
    Back,
    Quit,
}

impl Action {
    /// `true` for the actions that only a command runs. They work in every box.
    pub(crate) const fn is_command_only(self) -> bool {
        matches!(
            self,
            Self::Merge | Self::Split | Self::ToggleGroup | Self::Import
        )
    }
}

/// The keys after a prefix, for the key handler and for the hint in the status bar.
pub(crate) const PREFIXES: [Pair<Action>; 11] = [
    pair("g", "g", "top", Action::First),
    pair("g", "p", "list", Action::OpenList),
    pair("g", "w", "weather", Action::OpenWeather),
    pair("g", "t", "transport", Action::OpenTransport),
    pair("o", "a", "outdooractive", Action::OpenOutdooractive),
    pair(
        "o",
        "A",
        "change outdooractive",
        Action::ChangeOutdooractive,
    ),
    pair("o", "b", "brouter", Action::OpenBrouter),
    pair("o", "g", "google maps", Action::OpenMaps),
    pair("z", "m", "map layer", Action::NextLayer),
    pair("z", "a", "areas", Action::ToggleAreas),
    pair("z", "l", "legend", Action::ToggleLegend),
];

/// Holds the first key of a pair.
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
            KeyCode::Tab => Action::NextView,
            KeyCode::Char('/') => Action::Filter,
            KeyCode::Char('?') => Action::Help,
            KeyCode::Char('a') => Action::Add,
            KeyCode::Char('R') => Action::Rename,
            KeyCode::Char('d') => Action::Dates,
            KeyCode::Char('e') => Action::Edit,
            KeyCode::Char('D') => Action::ToggleStatus,
            KeyCode::Char('t') => Action::NextActivity,
            KeyCode::Char('x') => Action::Remove,
            KeyCode::Char('i') => Action::EnterBox,
            KeyCode::Char('r') => Action::Fetch,
            KeyCode::Char('m') => Action::MapLayer,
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
