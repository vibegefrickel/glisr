//! The path of a GPX file in the prompt of `:import`. A path that the terminal pastes from Finder has
//! quotes around it or a backslash before each space, and `~` stands for the home directory.

use std::path::{Path, PathBuf};

/// The path of the typed text. Quotes around the whole text go away. Without quotes, a
/// backslash keeps the next character, so `My\ Tour.gpx` is `My Tour.gpx`. A leading `~` is
/// `home`.
pub(crate) fn parse(text: &str, home: Option<&Path>) -> Result<PathBuf, String> {
    let text = text.trim();
    let path = unquote(text).map_or_else(|| unescape(text), str::to_owned);
    if path.is_empty() {
        return Err("the path is empty".to_owned());
    }
    let rest = match path.strip_prefix('~') {
        Some(rest) if rest.is_empty() || rest.starts_with('/') => rest.trim_start_matches('/'),
        _ => return Ok(PathBuf::from(path)),
    };
    let home = home.ok_or("the home directory is unknown, so ~ does not work")?;
    Ok(if rest.is_empty() {
        home.to_path_buf()
    } else {
        home.join(rest)
    })
}

/// The text inside single or double quotes. `None` when the text has no pair of quotes around
/// it.
fn unquote(text: &str) -> Option<&str> {
    ['"', '\'']
        .into_iter()
        .find_map(|quote| text.strip_prefix(quote)?.strip_suffix(quote))
}

/// Each backslash keeps the character after it and goes away itself.
fn unescape(text: &str) -> String {
    let mut path = String::with_capacity(text.len());
    let mut characters = text.chars();
    while let Some(character) = characters.next() {
        if character == '\\' {
            path.extend(characters.next());
        } else {
            path.push(character);
        }
    }
    path
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOME: &str = "/Users/example";

    fn parsed(text: &str) -> Result<PathBuf, String> {
        parse(text, Some(Path::new(HOME)))
    }

    #[test]
    fn a_plain_path_stays_as_it_is() {
        assert_eq!(
            parsed("  /tmp/tour.gpx \n"),
            Ok(PathBuf::from("/tmp/tour.gpx"))
        );
        assert_eq!(parsed("tour.gpx"), Ok(PathBuf::from("tour.gpx")));
    }

    #[test]
    fn the_tilde_is_the_home_directory() {
        assert_eq!(
            parsed("~/Downloads/tour.gpx"),
            Ok(PathBuf::from("/Users/example/Downloads/tour.gpx"))
        );
        assert_eq!(parsed("~"), Ok(PathBuf::from(HOME)));
        assert_eq!(parsed("~/"), Ok(PathBuf::from(HOME)));
        assert_eq!(
            parsed("~other/tour.gpx"),
            Ok(PathBuf::from("~other/tour.gpx"))
        );
        assert_eq!(
            parse("~/tour.gpx", None),
            Err("the home directory is unknown, so ~ does not work".to_owned())
        );
        assert_eq!(parse("/tmp/a.gpx", None), Ok(PathBuf::from("/tmp/a.gpx")));
    }

    #[test]
    fn quotes_around_the_path_go_away() {
        assert_eq!(
            parsed("'/Users/example/My Tours/Day 1.gpx'"),
            Ok(PathBuf::from("/Users/example/My Tours/Day 1.gpx"))
        );
        assert_eq!(
            parsed("\"~/My Tours/Day 1.gpx\""),
            Ok(PathBuf::from("/Users/example/My Tours/Day 1.gpx"))
        );
        assert_eq!(
            parsed("'it\\'s.gpx"),
            Ok(PathBuf::from("'it's.gpx")),
            "one quote is no pair"
        );
    }

    #[test]
    fn a_backslash_keeps_the_next_character() {
        assert_eq!(
            parsed("~/My\\ Tours/Day\\ 1\\ \\(Alps\\).gpx"),
            Ok(PathBuf::from("/Users/example/My Tours/Day 1 (Alps).gpx"))
        );
        assert_eq!(parsed("end\\"), Ok(PathBuf::from("end")));
    }

    #[test]
    fn an_empty_path_is_an_error() {
        for text in ["", "   ", "''", "\"\""] {
            assert_eq!(
                parsed(text),
                Err("the path is empty".to_owned()),
                "{text:?}"
            );
        }
    }
}
