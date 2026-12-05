//! The second page of the help of a tab: the data sources with their full credits. `?` or Tab
//! on the keys of the help shows it, and any other key closes the help.

use crossterm::event::{KeyCode, KeyEvent};
use ratatui::Frame;

use crate::tui::frame::{self, HelpView, Section, display_width};

/// A group of sources under one heading: the name of each source and its full credit.
pub(crate) type Group = (&'static str, Vec<(&'static str, String)>);

/// The column of the names, then of the credits. A long credit wraps onto the next rows.
const KEY_WIDTH: u16 = 9;
const TEXT_WIDTH: u16 = 25;

/// `true` for the keys that turn the help to the data sources: `?` and Tab.
pub(crate) const fn turns_page(key: &KeyEvent) -> bool {
    matches!(key.code, KeyCode::Char('?') | KeyCode::Tab)
}

/// Draws the box `title` with two columns of groups in the middle of the screen.
pub(crate) fn draw(frame: &mut Frame<'_>, title: &str, columns: [Vec<Group>; 2]) {
    with_view(title, columns, |view| {
        frame::draw_help(frame, frame.area(), view);
    });
}

/// Builds the view of `columns` with each credit wrapped to the credit column, and gives it to
/// `use_view`. The draw and the test of the size share it.
pub(crate) fn with_view<T>(
    title: &str,
    columns: [Vec<Group>; 2],
    use_view: impl FnOnce(&HelpView<'_>) -> T,
) -> T {
    let rows = columns.map(|groups| {
        groups
            .into_iter()
            .map(|(heading, sources)| (heading, wrapped(sources)))
            .collect::<Vec<_>>()
    });
    let entries = rows.each_ref().map(|groups| {
        groups
            .iter()
            .map(|(_, lines)| {
                lines
                    .iter()
                    .map(|(name, line)| (*name, line.as_str()))
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>()
    });
    let [left, right] = [0, 1].map(|column| {
        rows[column]
            .iter()
            .zip(&entries[column])
            .map(|((heading, _), lines)| (*heading, lines.as_slice()))
            .collect::<Vec<Section<'_>>>()
    });
    use_view(&HelpView {
        title,
        hint: None,
        columns: [&left, &right],
        key_width: KEY_WIDTH,
        text_width: TEXT_WIDTH,
    })
}

/// The rows of `sources`: the name before the first row of its credit, the rest of a long
/// credit on the next rows without a name.
fn wrapped(sources: Vec<(&'static str, String)>) -> Vec<(&'static str, String)> {
    sources
        .into_iter()
        .flat_map(|(name, credit)| {
            wrap(&credit, usize::from(TEXT_WIDTH))
                .into_iter()
                .enumerate()
                .map(move |(index, line)| (if index == 0 { name } else { "" }, line))
        })
        .collect()
}

/// `text` wrapped at its spaces to `width` cells. A word longer than the width keeps its own
/// line.
fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        match lines.last_mut() {
            Some(line) if display_width(line) + 1 + display_width(word) <= width => {
                line.push(' ');
                line.push_str(word);
            }
            _ => lines.push(word.to_owned()),
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use crossterm::event::KeyModifiers;
    use ratatui::layout::Rect;

    use super::*;

    #[test]
    fn a_long_credit_wraps_at_its_spaces_and_only_its_first_row_has_the_name() {
        let rows = wrapped(vec![(
            "BfN",
            "© Bundesamt für Naturschutz (BfN) 2025, GeoNutzV".to_owned(),
        )]);
        assert_eq!(
            rows,
            [
                ("BfN", "© Bundesamt für".to_owned()),
                ("", "Naturschutz (BfN) 2025,".to_owned()),
                ("", "GeoNutzV".to_owned()),
            ]
        );
        assert_eq!(
            wrap("averyveryverylongword x", 5),
            ["averyveryverylongword", "x"]
        );
        assert!(wrap("", 5).is_empty());
    }

    #[test]
    fn only_the_question_mark_and_tab_turn_the_page() {
        let key = |code| KeyEvent::new(code, KeyModifiers::NONE);
        assert!(turns_page(&key(KeyCode::Char('?'))));
        assert!(turns_page(&key(KeyCode::Tab)));
        assert!(!turns_page(&key(KeyCode::Char('q'))));
        assert!(!turns_page(&key(KeyCode::Esc)));
    }

    #[test]
    fn the_view_keeps_the_headings_and_the_rows() {
        let columns = [
            vec![(
                "Maps",
                vec![("OSM", "© OpenStreetMap contributors".to_owned())],
            )],
            vec![("Weather", vec![("forecast", "Open-Meteo".to_owned())])],
        ];
        let rows = with_view("Test data sources", columns, |view| {
            assert!(view.fits(Rect::new(0, 0, 80, 26)));
            view.columns
                .map(|sections| sections.iter().map(|(_, rows)| rows.len()).sum::<usize>())
        });
        assert_eq!(rows, [2, 1]);
    }
}
