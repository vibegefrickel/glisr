//! The help screen of the Routes tab (`?`): every key in two columns of sections, grouped by the
//! keys, the prefixes and the commands. Any key or click closes it.

use ratatui::Frame;

use crate::tui::frame::{self, HelpView, Section};

/// Two columns of sections in the three tiers: the keys, the prefixes and the commands. The
/// whole help fits the box that an 80x26 terminal gives it.
const COLUMNS: [&[Section<'static>]; 2] = [
    &[
        (
            "Keys: move",
            &[
                ("j k G", "next / previous / last"),
                ("l enter", "show the details"),
                ("ctrl+d u", "half a page down / up"),
                ("wheel", "scroll, with ctrl: zoom"),
                ("click", "select, drag: pan map"),
            ],
        ),
        (
            "Keys: details boxes",
            &[
                ("h j k l", "focus a box, h: the list"),
                ("i e  esc", "enter a box / leave it"),
                ("hjkl =-0", "map: pan / zoom / fit"),
                ("m a", "in the map: layer / areas"),
                ("jk enter", "POIs, links: move/open"),
                ("a e x JK", "link add/edit/remove/move"),
                ("r", "POIs, areas: fetch again"),
            ],
        ),
        (
            "Keys: glisr",
            &[
                ("H L", "previous / next tab"),
                ("B ctrl+b", "layout / hide the list"),
                ("? : q", "help / commands / quit"),
            ],
        ),
    ],
    &[
        (
            "Keys: adventure",
            &[
                ("a R", "add / rename"),
                ("d e", "dates / notes, post-trip"),
                ("D t", "done / activity"),
                ("x", "remove, a view: its track"),
                ("/ esc", "filter name, town / clear"),
                ("tab", "view both/planned/tracked"),
            ],
        ),
        (
            "Prefixes",
            &[
                ("g g  g p", "top / packing list, Gear"),
                ("g w  g t", "weather / trips, search"),
                ("o b  o a", "brouter / Outdooractive"),
                ("o A  o g", "Outdooractive url / Maps"),
                ("zm za zl", "map layer/areas/legend"),
            ],
        ),
        (
            "Commands",
            &[
                (":import", "GPX file into the view"),
                (":merge", "into another adventure"),
                (":split", "the view track out"),
                (":group", "solo / group trip"),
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
    title: "Routes keys",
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

    /// The widths are fixed, so the draw cuts a longer key or description without a sign.
    #[test]
    fn every_entry_fits_its_column_and_the_box_fits_80x26() {
        assert_eq!(VIEW.first_misfit(), None);
        assert!(VIEW.fits(Rect::new(0, 0, 80, 26)));
    }

    #[test]
    fn the_help_groups_the_keys_the_prefixes_and_the_commands() {
        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 26)).unwrap();
        terminal.draw(draw).unwrap();
        let text = frame::buffer::joined(terminal.backend().buffer());
        for line in [
            "Routes keys",
            "Keys: details boxes",
            "Prefixes",
            "Commands",
            "view both/planned/tracked",
            "map: pan / zoom / fit",
            "in the map: layer / areas",
            "link add/edit/remove/move",
            "POIs, areas: fetch again",
            "map layer/areas/legend",
            "weather / trips, search",
            "brouter / Outdooractive",
            "Outdooractive url / Maps",
            ":import",
            ":merge",
            ":split",
            ":group",
            "select, drag: pan map",
        ] {
            assert!(text.contains(line), "{line}: {text}");
        }
        for old in ["g m", "M S", "D t T"] {
            assert!(!text.contains(old), "{old}: {text}");
        }
    }
}
