//! The help screen (`?`): every key in two columns of sections, grouped by the keys, the prefixes
//! and the commands. `?` or Tab shows the data sources with their licences, any other key or a
//! click closes it.

use ratatui::Frame;

use crate::tui::{
    prefix,
    sources::{self, Group},
    weather::{
        frame::{self, HelpView, Section},
        keys::PREFIXES,
    },
};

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
        ("Prefixes", &[]),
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
    hint: Some("? sources  any key closes"),
    columns: COLUMNS,
    key_width: KEY_WIDTH,
    text_width: TEXT_WIDTH,
};

/// The help box in the middle of the screen, over the panes.
pub(crate) fn draw(frame: &mut Frame<'_>) {
    prefix::with_help(&VIEW, &PREFIXES, |view| {
        frame::draw_help(frame, frame.area(), view);
    });
}

/// The title of the second page of the help.
const SOURCES_TITLE: &str = "Weather data sources";

/// The full credit of each source of the tab.
fn source_columns() -> [Vec<Group>; 2] {
    [
        vec![
            (
                "Forecast",
                vec![("forecast", "Open-Meteo.com, CC BY 4.0".to_owned())],
            ),
            (
                "Place search",
                vec![("search", "Open-Meteo.com, GeoNames, CC BY 4.0".to_owned())],
            ),
        ],
        vec![(
            "Nominatim: the name of a point",
            vec![("names", "© OpenStreetMap contributors, ODbL".to_owned())],
        )],
    ]
}

/// The second page of the help: the full credit of each source.
pub(crate) fn draw_sources(frame: &mut Frame<'_>) {
    sources::draw(frame, SOURCES_TITLE, source_columns());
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
        let fits = prefix::with_help(&VIEW, &PREFIXES, |view| {
            view.first_misfit().is_none() && view.fits(Rect::new(0, 0, 80, 26))
        });
        assert!(fits);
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
        assert!(!title_row.contains("? sources"), "{title_row}");
        assert!(
            rows.iter()
                .any(|row| row.contains("? sources  any key closes"))
        );
        let entry_row = rows
            .iter()
            .find(|row| row.contains("next / previous"))
            .unwrap();
        assert_eq!(column(entry_row, "j k"), title_column);
    }

    #[test]
    fn the_data_sources_name_each_source_and_its_licence() {
        let fits = sources::with_view(SOURCES_TITLE, source_columns(), |view| {
            view.first_misfit().is_none() && view.fits(Rect::new(0, 0, 80, 26))
        });
        assert!(fits);
        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 26)).unwrap();
        terminal.draw(draw_sources).unwrap();
        let text = frame::buffer::joined(terminal.backend().buffer());
        for line in [
            "Weather data sources",
            "Open-Meteo.com, CC BY 4.0",
            "Open-Meteo.com, GeoNames,",
            "Nominatim",
            "© OpenStreetMap",
            "contributors, ODbL",
        ] {
            assert!(text.contains(line), "{line}: {text}");
        }
        assert!(!rows(80, 26).join("\n").contains("Open-Meteo"));
    }

    #[test]
    fn a_narrow_screen_gets_one_column() {
        let text = rows(50, 48).join("\n");
        for line in ["places / weather", "next / previous, 3 days"] {
            assert!(text.contains(line), "{line} is cut in\n{text}");
        }
    }
}
