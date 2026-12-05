//! The help screen (`?`): every key in two columns of sections, grouped by the keys, the prefixes
//! and the commands. Any key or click closes it.

use ratatui::Frame;

use crate::tui::{
    gear::{
        frame::{self, HelpView, Section},
        keys::PREFIXES,
    },
    prefix,
};

/// Two columns of sections in the three tiers: the keys, the prefixes and the commands. The
/// whole help fits the box that an 80x26 terminal gives it, and the bar under the box stays in
/// view.
const COLUMNS: [&[Section<'static>]; 2] = [
    &[
        (
            "Keys: move",
            &[
                ("j k", "next / previous"),
                ("G  t", "last / chart measure"),
                ("h l esc", "left / right pane"),
                ("tab", "pane / list details"),
                ("enter", "open the entry or link"),
                ("/ esc", "filter the pane / clear"),
                ("J K", "move the entry down / up"),
            ],
        ),
        (
            "Keys: dialogs",
            &[
                ("y esc", "answer / cancel"),
                ("↑↓ ^j ^k", "picker: next / previous"),
                ("enter ^s", "take, next field / save"),
                ("tab ⇧tab", "form: next / previous"),
            ],
        ),
        ("Prefixes", &[]),
    ],
    &[
        (
            "Keys: edit",
            &[
                ("a A", "add an entry / category"),
                ("e R", "edit, describe / rename"),
                ("c i", "pick a category / kind"),
                ("x s + -", "remove / star / quantity"),
                ("w C %", "worn consumable partner"),
                ("u ! $", "undecided reweigh luxury"),
                ("v", "review: look at it again"),
                ("space U", "pack row / unpack all"),
                ("p P", "put after / before"),
            ],
        ),
        (
            "Keys: glisr",
            &[
                ("B ^b :", "boxes, hide lists, :help"),
                ("H L q ^c", "tab left / right, quit"),
            ],
        ),
        (
            "Commands",
            &[
                (":merge", "merge into another item"),
                (":template", "template / trip list"),
            ],
        ),
    ],
];
/// The column of the keys, then of the descriptions.
const KEY_WIDTH: u16 = 10;
const TEXT_WIDTH: u16 = 24;
/// The help box keeps a margin of 4 columns, so on 80 columns it has 76 cells.
const COLUMNS_ON_80X26: u16 = 80 - 4;
// Both columns, the gap, the padding and the border fit the box on 80 columns.
const _: () = assert!(frame::help_width(KEY_WIDTH, TEXT_WIDTH) <= COLUMNS_ON_80X26);

/// The keys of the help for the frame.
const VIEW: HelpView<'static> = HelpView {
    title: "glisr keys",
    hint: None,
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

    #[test]
    fn a_narrow_screen_gets_one_column() {
        let text = rows(50, 48).join("\n");
        for line in [
            "left / right pane",
            "top / routes / order",
            "cut / copy",
            "template / trip list",
            "merge into another item",
            "next field / save",
        ] {
            assert!(text.contains(line), "{line} is cut in\n{text}");
        }
    }
}
