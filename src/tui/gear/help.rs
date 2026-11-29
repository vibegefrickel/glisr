//! The help screen (`?`): every key in two columns of sections. Any key or click closes it.

use ratatui::Frame;

use crate::tui::gear::frame::{self, HelpView, Section};

/// Two columns of sections. The whole help fits the box that an 80x26 terminal gives it, and
/// the bar under the box stays in view.
const COLUMNS: [&[Section<'static>]; 2] = [
    &[
        (
            "Move",
            &[
                ("j k", "next / previous"),
                ("g g  G", "first / last"),
                ("h l esc", "left / right pane"),
                ("tab", "pane / list details"),
                ("enter", "open the entry or link"),
                ("g r", "list: adventure in Routes"),
                ("/ esc", "filter the pane / clear"),
                ("t o", "next measure / row order"),
                ("J K", "move the entry down / up"),
            ],
        ),
        (
            "Dialogs",
            &[
                ("y esc", "answer / cancel"),
                ("↑↓ ^j ^k", "picker: next / previous"),
                ("enter", "take / next field"),
                ("tab ⇧tab", "form: next / previous"),
                ("^s", "form: save"),
            ],
        ),
    ],
    &[
        (
            "Edit",
            &[
                ("a A", "add an entry / category"),
                ("e R", "edit or describe / rename"),
                ("c i", "pick a category / kind"),
                ("M", "merge into another item"),
                ("x s T", "remove / star / template"),
                ("+ -", "quantity up / down"),
                ("w C %", "worn consumable partner"),
                ("u ! $", "undecided reweigh luxury"),
                ("v", "review: look at it again"),
                ("space U", "pack the row / unpack all"),
                ("dd yy", "cut / copy to the buffer"),
                ("p P", "put after / before"),
            ],
        ),
        (
            "glisr",
            &[
                ("B ^b :", "boxes, hide lists, :help"),
                ("H L q ^c", "tab left / right, quit"),
                ("mouse", "wheel scroll, click focus"),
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
    title: "glisr keys",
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
        let buffer = frame::buffer::drawn(width, height, draw);
        frame::buffer::rows(&buffer)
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

    #[test]
    fn a_narrow_screen_gets_one_column() {
        let text = rows(50, 42).join("\n");
        for line in [
            "left / right pane",
            "next measure / row order",
            "click focus",
            "merge into another item",
            "form: save",
        ] {
            assert!(text.contains(line), "{line} is cut in\n{text}");
        }
    }
}
