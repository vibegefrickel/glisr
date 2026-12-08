//! The place search of Open-Meteo and the reverse lookup of Nominatim (OpenStreetMap), which
//! gives the closest name for coordinates. `add` and `list` are the commands `glisr weather add`
//! and `glisr weather list`.

pub(crate) mod add;
pub(crate) mod coordinates;
pub(crate) mod list;
pub(crate) mod local;
pub(crate) mod reverse;
pub(crate) mod search;

/// A name from the network or from a GPX file without control characters. The TUI and the
/// commands show the names, and an escape character in a name can control the terminal.
/// The function deletes a control character and adds no space.
pub(crate) fn plain(text: String) -> String {
    if text.chars().any(char::is_control) {
        text.chars()
            .filter(|character| !character.is_control())
            .collect()
    } else {
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_loses_its_control_characters() {
        assert_eq!(plain("Leip\u{1b}[31mzig\n".to_owned()), "Leip[31mzig");
        assert_eq!(plain("Weißenbach am Lech".to_owned()), "Weißenbach am Lech");
    }
}
