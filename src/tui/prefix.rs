//! The prefix keys of every tab: `g` goes, `o` opens outside glisr and `z` changes the view. One
//! table per tab feeds the key handler and the hint in the status bar, so the two cannot differ.

use crossterm::event::KeyCode;

use crate::tui::frame::{self, BarText, PrefixKey};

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
pub(crate) fn start<A>(table: &[Pair<A>], code: KeyCode) -> Option<&'static str> {
    let mut buffer = [0; 4];
    let typed = text(code, &mut buffer)?;
    table
        .iter()
        .find(|pair| pair.key.prefix == typed)
        .map(|pair| pair.key.prefix)
}

/// The action of `code` after `prefix`. `None` for a key that does not complete the prefix.
pub(crate) fn action<A: Copy>(table: &[Pair<A>], prefix: &str, code: KeyCode) -> Option<A> {
    let mut buffer = [0; 4];
    let typed = text(code, &mut buffer)?;
    table
        .iter()
        .find(|pair| pair.key.prefix == prefix && pair.key.key == typed)
        .map(|pair| pair.action)
}

/// The hint of the keys after the pending `prefix`, for the middle of the status bar.
pub(crate) fn hint<A>(table: &[Pair<A>], prefix: Option<&str>) -> Option<BarText> {
    let keys: Vec<PrefixKey<'_>> = table.iter().map(|pair| pair.key).collect();
    frame::prefix_hint(&keys, prefix?, frame::note())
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
}
