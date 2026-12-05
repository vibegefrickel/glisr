//! The help screen (`?`): every key in two columns of sections, grouped by the keys, the prefixes
//! and the commands, and the data sources with their licences. Any key or click closes it.

use ratatui::Frame;

use crate::tui::weather::frame::{self, HelpView, Section};

/// Two columns of sections in the three tiers: the keys, the prefixes and the commands. The
/// whole help fits the box that an 80x26 terminal gives it.
const COLUMNS: [&[Section<'static>]; 2] = [
    &[
        (
            "Keys: move",
            &[
                ("j k", "next / previous, 3 days"),
                ("h l", "places / weather"),
                ("G", "last place / last 3 days"),
                ("ctrl+d u", "half a page down / up"),
                ("enter", "show the weather"),
                ("esc", "back to the places"),
            ],
        ),
        (
            "Keys: glisr",
            &[
                ("H L", "previous / next tab"),
                ("B", "maximal (default)/minimal"),
                ("ctrl+b", "hide / show the places"),
                ("? : q", "help / commands / quit"),
                ("mouse", "wheel scroll, click pick"),
            ],
        ),
        (
            "Commands",
            &[
                (":reload", "fetch all places, as r"),
                (":delete!", "remove without a question"),
            ],
        ),
    ],
    &[
        (
            "Keys: places",
            &[
                ("/ esc", "filter by name / clear it"),
                ("a", "add by name/coordinates"),
                ("R", "rename"),
                ("x  y", "remove, after a question"),
                ("s", "star / unstar"),
                ("r", "fetch all places"),
                ("J K", "move in the group"),
            ],
        ),
        (
            "Prefixes",
            &[
                ("g g", "first / first 3 days"),
                ("o o", "open in the browser"),
            ],
        ),
        (
            "Data",
            &[
                ("forecast", "Open-Meteo, CC BY 4.0"),
                ("names", "OpenStreetMap, ODbL"),
            ],
        ),
    ],
];
/// The column of the keys, then of the descriptions.
const KEY_WIDTH: u16 = 9;
const TEXT_WIDTH: u16 = 25;
/// The help box keeps a margin of 4 columns, so on 80 columns it has 76 cells.
const COLUMNS_ON_80X26: u16 = 80 - 4;
// Both columns, the gap, the padding and the border fit the box on 80 columns.
const _: () = assert!(frame::help_width(KEY_WIDTH, TEXT_WIDTH) <= COLUMNS_ON_80X26);

/// The keys of the help for the frame.
const VIEW: HelpView<'static> = HelpView {
    title: "Weather keys",
    columns: COLUMNS,
    key_width: KEY_WIDTH,
    text_width: TEXT_WIDTH,
};

/// The help box in the middle of the screen, over the panes.
pub(crate) fn draw(frame: &mut Frame<'_>) {
    frame::draw_help(frame, frame.area(), &VIEW);
}

#[cfg(test)]
mod tests {
    use ratatui::layout::Rect;

    use super::*;

    fn rows(width: u16, height: u16) -> Vec<String> {
        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::TestBackend::new(width, height)).unwrap();
        terminal.draw(draw).unwrap();
        frame::buffer::rows(terminal.backend().buffer())
    }

    /// The widths are fixed, so the draw cuts a longer key or description without a sign.
    #[test]
    fn every_entry_fits_its_column_and_the_box_fits_80x26() {
        assert_eq!(VIEW.first_misfit(), None);
        assert!(VIEW.fits(Rect::new(0, 0, 80, 26)));
    }

    /// The box on 80x26 shows every key and every description whole.
    #[test]
    fn an_80x26_screen_shows_every_key() {
        let rows = rows(80, 26);
        for (_, keys) in COLUMNS.iter().flat_map(|column| column.iter()) {
            for (name, text) in *keys {
                let entry = format!("{name:<width$}{text}", width = usize::from(KEY_WIDTH));
                assert!(
                    rows.iter().any(|row| row.contains(&entry)),
                    "{entry:?} is missing or cut in\n{}",
                    rows.join("\n")
                );
            }
        }
    }

    /// The body starts under the first letter of the title.
    #[test]
    fn the_body_starts_under_the_title() {
        let rows = rows(80, 26);
        let title_row = rows
            .iter()
            .find(|row| row.contains("Weather keys"))
            .unwrap();
        let column = |row: &str, needle: &str| row.split_once(needle).unwrap().0.chars().count();
        let title_column = column(title_row, "Weather keys");
        let entry_row = rows
            .iter()
            .find(|row| row.contains("next / previous"))
            .unwrap();
        assert_eq!(column(entry_row, "j k"), title_column);
    }

    #[test]
    fn the_help_names_the_data_sources_and_their_licences() {
        let text = rows(80, 26).join("\n");
        assert!(text.contains("Open-Meteo, CC BY 4.0"), "{text}");
        assert!(text.contains("OpenStreetMap, ODbL"), "{text}");
    }

    #[test]
    fn a_narrow_screen_gets_one_column() {
        let text = rows(50, 48).join("\n");
        for line in [
            "places / weather",
            "next / previous, 3 days",
            "Open-Meteo, CC BY 4.0",
        ] {
            assert!(text.contains(line), "{line} is cut in\n{text}");
        }
    }
}
