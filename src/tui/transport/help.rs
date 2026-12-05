//! The help screen of the Transport tab (`?`): every key in two columns of sections, grouped by
//! the keys, the prefixes and the commands. `?` or Tab shows the data sources, any other key or
//! a click closes it.

use ratatui::Frame;

use crate::tui::{
    frame::{self, HelpView, Section},
    prefix,
    sources::{self, Group},
    transport::keys::PREFIXES,
};

/// Two columns of sections in the three tiers: the keys, the prefixes and the commands.
const COLUMNS: [&[Section<'static>]; 2] = [
    &[
        (
            "Keys: move",
            &[
                ("j k", "next / previous, way"),
                ("l tab", "results, ways"),
                ("h esc", "back to the list"),
                ("g g  G", "search / last"),
                ("wheel", "next / previous"),
                ("click", "search, entry, result"),
            ],
        ),
        (
            "Keys: search",
            &[
                ("s enter", "edit the search"),
                ("tab", "from / to, empty: home"),
                ("to", "place, then the time"),
                ("time", "Bern at 18, tue around 9"),
                ("around", "departs 30 min before"),
                ("by", "arrives by the time"),
                ("→ ↑ ↓", "complete / move the day"),
                ("enter", "search, esc leave"),
            ],
        ),
    ],
    &[
        (
            "Keys: transport",
            &[
                ("a enter", "save the result"),
                ("R", "search the way back"),
                ("x", "remove both ways"),
                ("A", "link / unlink adventure"),
            ],
        ),
        ("Prefixes", &[]),
        ("Commands", &[(":delete!", "remove without a question")]),
        (
            "Keys: glisr",
            &[
                ("H L", "previous / next tab"),
                ("B ctrl+b", "layout / hide the list"),
                ("? :", "this help / commands"),
                ("q ctrl+c", "quit"),
            ],
        ),
    ],
];

const KEY_WIDTH: u16 = 9;
const TEXT_WIDTH: u16 = 25;
/// The help box keeps a margin of 4 columns, so on 80 columns it has 76 cells.
const COLUMNS_ON_80X26: u16 = 80 - 4;
// Both columns, the gap, the padding and the border fit the box on 80 columns.
const _: () = assert!(frame::help_width(KEY_WIDTH, TEXT_WIDTH) <= COLUMNS_ON_80X26);

/// The keys of the help for the frame.
const VIEW: HelpView<'static> = HelpView {
    title: "Transport keys",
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
const SOURCES_TITLE: &str = "Transport data sources";

/// The source of the trips and the stops, with the page of its data sources.
fn source_columns() -> [Vec<Group>; 2] {
    [
        vec![(
            "Transitous: trips and stops",
            vec![("data", "transitous.org/sources".to_owned())],
        )],
        Vec::new(),
    ]
}

/// The second page of the help: the source of the trips.
pub(crate) fn draw_sources(frame: &mut Frame<'_>) {
    sources::draw(frame, SOURCES_TITLE, source_columns());
}

#[cfg(test)]
mod tests {
    use ratatui::layout::Rect;

    use super::*;

    /// The widths are fixed, so the draw cuts a longer key or description without a sign.
    #[test]
    fn every_entry_fits_its_column_and_the_box_fits_80x26() {
        let fits = prefix::with_help(&VIEW, &PREFIXES, |view| {
            view.first_misfit().is_none() && view.fits(Rect::new(0, 0, 80, 26))
        });
        assert!(fits);
    }

    #[test]
    fn the_data_sources_name_transitous_and_the_keys_do_not() {
        let fits = sources::with_view(SOURCES_TITLE, source_columns(), |view| {
            view.first_misfit().is_none() && view.fits(Rect::new(0, 0, 80, 26))
        });
        assert!(fits);
        let text = |draw: fn(&mut Frame<'_>)| {
            let mut terminal =
                ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 26)).unwrap();
            terminal.draw(draw).unwrap();
            frame::buffer::joined(terminal.backend().buffer())
        };
        let page = text(draw_sources);
        assert!(page.contains("Transport data sources"), "{page}");
        assert!(page.contains("transitous.org/sources"), "{page}");
        let keys = text(draw);
        assert!(!keys.contains("transitous.org"));
        // The bottom border names the page of the sources, and the title does not.
        assert!(keys.contains("? sources  any key closes"), "{keys}");
        assert!(!keys.contains("keys · ? sources"), "{keys}");
    }
}
