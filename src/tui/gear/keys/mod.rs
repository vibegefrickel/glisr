//! The key map: a key event becomes an action. The app state gives the action its meaning in
//! the current pane.

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use crate::{
    model::Flag,
    tui::{
        gear::frame,
        prefix::{self, Pair, pair},
    },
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
    /// `zo`: the next order of the rows of a list.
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
    /// `:merge`: merges the item into another item. No key runs it.
    Merge,
    /// `x`: removes the entry, after a question when more goes with it.
    Remove,
    /// `s`: stars a list or takes its star.
    Star,
    /// `i`: picks the kind of a list, which gives the list its icon.
    Kind,
    /// `:template`: marks a list as a template for the packing list of an adventure, or as a
    /// trip list. No key runs it.
    Template,
    /// `+`: one more of the row.
    More,
    /// `-`: one less of the row, down to 0.
    Less,
    /// `w` `C` `%` `u` `!` `$` `v`: turns over one flag of the row.
    Toggle(Flag),
    /// Space: turns over the mark `packed` of the row and moves to the next row.
    Pack,
    /// `U`: takes the mark `packed` from every row of the list, after a question.
    Unpack,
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
                | Self::Template
                | Self::More
                | Self::Less
                | Self::Toggle(_)
                | Self::Pack
                | Self::Unpack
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

/// The keys after a prefix, for the key handler and for the hint in the status bar.
pub(crate) const PREFIXES: [Pair<Action>; 5] = [
    pair("g", "g", "top", Action::First),
    pair("g", "r", "routes", Action::OpenAdventure),
    pair("z", "o", "order", Action::NextOrder),
    pair("d", "d", "cut", Action::Cut),
    pair("y", "y", "copy", Action::Copy),
];

/// Holds the first key of a pair, because one key event alone cannot tell `g g` from `g r`.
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
            KeyCode::Tab => Action::OtherPane,
            KeyCode::Enter => Action::Enter,
            KeyCode::Char('/') => Action::Filter,
            KeyCode::Char('?') => Action::Help,
            KeyCode::Char('B') => Action::ToggleLayout,
            KeyCode::Char('t') => Action::NextMeasure,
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
        ' ' => Action::Pack,
        'U' => Action::Unpack,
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
mod tests;
