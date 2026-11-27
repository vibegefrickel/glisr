//! The help screen of the Transport tab (`?`): every key in two columns of sections. Any key or
//! click closes it.

use ratatui::Frame;

use crate::tui::frame::{self, HelpView, Section};

/// Two columns of sections.
const COLUMNS: [&[Section<'static>]; 2] = [
    &[
        (
            "Move",
            &[
                ("j k", "next / previous"),
                ("l enter", "show the trips"),
                ("h esc", "back to the list"),
                ("g g  G", "first / last"),
                ("wheel", "next / previous"),
                ("click", "select an entry, a box"),
            ],
        ),
        (
            "glisr",
            &[
                ("H L", "previous / next tab"),
                ("B ctrl+b", "layout / hide the list"),
                ("? :", "this help / commands"),
                ("q ctrl+c", "quit"),
            ],
        ),
    ],
    &[
        (
            "Transport",
            &[
                ("tab", "outbound / return box"),
                ("f", "search: d 7:00 or a 10:00"),
                ("x", "remove the box trip"),
                ("a", "add: pick an adventure"),
                ("o d", "bahn.de with the trip"),
                ("o l", "trip planner of l.de"),
                ("g r", "adventure in Routes"),
                ("g p", "packing list in Gear"),
            ],
        ),
        (
            "Search",
            &[
                ("home", "1st starred Weather place"),
                ("date", "start / end of adventure"),
                ("data", "transitous.org/sources"),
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
}
