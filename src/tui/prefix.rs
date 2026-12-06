//! The prefix keys of every tab: `g` goes, `o` opens outside glisr and `z` changes the view. One
//! table per tab feeds the key handler and the hint in the status bar, so the two cannot differ.

use std::{marker::PhantomData, ops::ControlFlow};

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use crate::tui::frame::{self, BarText, HelpView, PrefixKey, Section};

/// Holds the first key of a pair, because one key event alone cannot tell `g g` from `g r`. Each
/// tab maps its plain keys in its own `impl KeyMap<Action>`.
#[derive(Debug)]
pub(crate) struct KeyMap<A> {
    pending: Option<&'static str>,
    action: PhantomData<A>,
}

impl<A> Default for KeyMap<A> {
    fn default() -> Self {
        Self {
            pending: None,
            action: PhantomData,
        }
    }
}

impl<A: Copy> KeyMap<A> {
    /// Drops the first key of a pair, so a key on another tab or a click cannot complete it.
    pub(crate) const fn reset(&mut self) {
        self.pending = None;
    }

    /// The prefix that waits for its second key, for the hint in the status bar.
    pub(crate) const fn pending(&self) -> Option<&'static str> {
        self.pending
    }

    /// The start that every tab shares: a release, the list key, a Ctrl key and the pairs of
    /// `table` end the key here. A second key that does not complete a pair only drops it.
    /// `Continue` hands a plain key to the tab.
    pub(crate) fn step<'table>(
        &mut self,
        key: KeyEvent,
        table: impl IntoIterator<Item = &'table Pair<A>>,
        list: A,
        control: impl FnOnce(KeyCode) -> Option<A>,
    ) -> ControlFlow<Option<A>, KeyEvent>
    where
        A: 'table,
    {
        if key.kind == KeyEventKind::Release {
            return ControlFlow::Break(None);
        }
        let pending = self.pending.take();
        if frame::is_list_key(&key) {
            return ControlFlow::Break(Some(list));
        }
        if key.modifiers.contains(KeyModifiers::CONTROL) {
            return ControlFlow::Break(control(key.code));
        }
        if let Some(prefix) = pending {
            return ControlFlow::Break(action(table, prefix, key.code));
        }
        if let Some(prefix) = start(table, key.code) {
            self.pending = Some(prefix);
            return ControlFlow::Break(None);
        }
        ControlFlow::Continue(key)
    }
}

/// One key after a prefix, with its action.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Pair<A> {
    pub(crate) key: PrefixKey<'static>,
    pub(crate) action: A,
}

/// A row of a table: `prefix`, then `key`, gives `action`. The hint names it `label`.
pub(crate) const fn pair<A>(
    prefix: &'static str,
    key: &'static str,
    label: &'static str,
    action: A,
) -> Pair<A> {
    Pair {
        key: PrefixKey { prefix, key, label },
        action,
    }
}

/// The text of a plain character key, as the table writes it.
const fn text(code: KeyCode, buffer: &mut [u8; 4]) -> Option<&str> {
    let KeyCode::Char(character) = code else {
        return None;
    };
    Some(character.encode_utf8(buffer))
}

/// The prefix that `code` starts, if a row of `table` has it.
pub(crate) fn start<'table, A: 'table>(
    table: impl IntoIterator<Item = &'table Pair<A>>,
    code: KeyCode,
) -> Option<&'static str> {
    let mut buffer = [0; 4];
    let typed = text(code, &mut buffer)?;
    table
        .into_iter()
        .find(|pair| pair.key.prefix == typed)
        .map(|pair| pair.key.prefix)
}

/// The action of `code` after `prefix`. `None` for a key that does not complete the prefix.
pub(crate) fn action<'table, A: Copy + 'table>(
    table: impl IntoIterator<Item = &'table Pair<A>>,
    prefix: &str,
    code: KeyCode,
) -> Option<A> {
    let mut buffer = [0; 4];
    let typed = text(code, &mut buffer)?;
    table
        .into_iter()
        .find(|pair| pair.key.prefix == prefix && pair.key.key == typed)
        .map(|pair| pair.action)
}

/// The hint of the keys after the pending `prefix`, for the middle of the status bar. Every tab
/// draws it only in its normal mode, so a tab passes `None` in another mode.
pub(crate) fn hint<'table, A: 'table>(
    table: impl IntoIterator<Item = &'table Pair<A>>,
    prefix: Option<&str>,
) -> Option<BarText> {
    let keys: Vec<PrefixKey<'_>> = table.into_iter().map(|pair| pair.key).collect();
    frame::prefix_hint(&keys, prefix?, frame::note())
}

/// The title of the section of a help that the rows of the table fill.
const HELP_SECTION: &str = "Prefixes";

/// The rows of the help section of `table`: as many pairs in a row as the key fits in fewer
/// than `key_width` cells and the labels fit in `text_width` cells, as `gg gp` with
/// `top / list`. The help of an 80x26 screen has few rows for the prefixes.
fn help_rows<A>(table: &[Pair<A>], key_width: usize, text_width: usize) -> Vec<(String, String)> {
    let mut rows = Vec::new();
    let mut pairs = table.iter().map(|pair| pair.key).peekable();
    while let Some(first) = pairs.next() {
        let mut key = format!("{}{}", first.prefix, first.key);
        let mut text = first.label.to_owned();
        while let Some(next) = pairs.next_if(|next| {
            key.len() + 3 < key_width && text.len() + 3 + next.label.len() <= text_width
        }) {
            key = format!("{key} {}{}", next.prefix, next.key);
            text = format!("{text} / {}", next.label);
        }
        rows.push((key, text));
    }
    rows
}

/// Gives `show` the help `view` with the rows of `table` in its section "Prefixes", so the help
/// and the keys cannot differ.
pub(crate) fn with_help<A, R>(
    view: &HelpView<'_>,
    table: &[Pair<A>],
    show: impl FnOnce(&HelpView<'_>) -> R,
) -> R {
    let rows = help_rows(
        table,
        usize::from(view.key_width),
        usize::from(view.text_width),
    );
    let rows: Vec<(&str, &str)> = rows
        .iter()
        .map(|(key, text)| (key.as_str(), text.as_str()))
        .collect();
    let columns = view.columns.map(|sections| {
        sections
            .iter()
            .map(|&(title, keys)| -> Section<'_> {
                (title, if title == HELP_SECTION { &rows } else { keys })
            })
            .collect::<Vec<_>>()
    });
    show(&HelpView {
        columns: columns.each_ref().map(Vec::as_slice),
        ..*view
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const TABLE: [Pair<u8>; 3] = [
        pair("g", "g", "top", 1),
        pair("g", "p", "list", 2),
        pair("z", "m", "layer", 3),
    ];

    #[test]
    fn a_prefix_starts_only_with_a_key_of_the_table() {
        assert_eq!(start(&TABLE, KeyCode::Char('g')), Some("g"));
        assert_eq!(start(&TABLE, KeyCode::Char('z')), Some("z"));
        assert_eq!(start(&TABLE, KeyCode::Char('p')), None);
        assert_eq!(start(&TABLE, KeyCode::Enter), None);
    }

    #[test]
    fn the_second_key_gives_the_action_of_its_row() {
        assert_eq!(action(&TABLE, "g", KeyCode::Char('p')), Some(2));
        assert_eq!(action(&TABLE, "z", KeyCode::Char('m')), Some(3));
        assert_eq!(action(&TABLE, "z", KeyCode::Char('p')), None);
        assert_eq!(action(&TABLE, "g", KeyCode::Esc), None);
    }

    #[test]
    fn the_hint_lists_the_keys_of_the_pending_prefix() {
        let hint = hint(&TABLE, Some("g")).unwrap();
        assert_eq!(hint.parts, ["g:", "g top", "p list"]);
        assert!(super::hint(&TABLE, None).is_none());
        assert!(super::hint(&TABLE, Some("o")).is_none());
        // The tables call `pair` in a const, so the run of the tests calls it once more here.
        assert_eq!(pair("o", "b", "brouter", 4).key.label, "brouter");
    }

    #[test]
    fn the_help_rows_pack_the_pairs_that_fit_the_columns() {
        let rows = help_rows(&TABLE, 9, 12);
        assert_eq!(
            rows,
            [
                ("gg gp".to_owned(), "top / list".to_owned()),
                ("zm".to_owned(), "layer".to_owned()),
            ]
        );
        // The key `gg gp zm` takes 8 cells, and a key needs one free cell after it.
        assert_eq!(help_rows(&TABLE, 9, 25).len(), 1);
        assert_eq!(help_rows(&TABLE, 8, 25).len(), 2);
        assert_eq!(help_rows(&TABLE, 9, 9).len(), 3);
    }

    #[test]
    fn the_help_gets_the_rows_in_its_prefix_section() {
        const SECTIONS: &[Section<'static>] = &[("Keys", &[("q", "quit")]), (HELP_SECTION, &[])];
        let view = HelpView {
            title: "Keys",
            hint: None,
            columns: [SECTIONS, &[]],
            key_width: 9,
            text_width: 25,
        };
        let shown = with_help(&view, &TABLE, |view| {
            view.columns[0]
                .iter()
                .map(|(title, keys)| (title.to_string(), keys.len()))
                .collect::<Vec<_>>()
        });
        assert_eq!(
            shown,
            [("Keys".to_owned(), 1), (HELP_SECTION.to_owned(), 1)]
        );
    }
}
