//! The help screen of the Routes tab (`?`): every key in two columns of sections. Any key or
//! click closes it.

use ratatui::Frame;

use crate::tui::frame::{self, HelpView, Section};

/// Two columns of sections. The whole help fits the box that an 80x26 terminal gives it.
const COLUMNS: [&[Section<'static>]; 2] = [
    &[
        (
            "Move",
            &[
                ("j k gg G", "next/previous/first/last"),
                ("l enter", "show the details"),
                ("ctrl+d u", "half a page down / up"),
                ("wheel", "scroll, with ctrl: zoom"),
                ("click", "select, drag: pan map"),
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
        (
            "Details boxes",
            &[
                ("h j k l", "focus a box, h: the list"),
                ("i e  esc", "enter a box / leave it"),
                ("hjkl =-0", "map: pan / zoom / fit"),
                ("jk enter", "POIs, links: move/open"),
                ("a e x JK", "add/edit/remove/move link"),
                ("o g", "POI in Google Maps"),
            ],
        ),
    ],
    &[
        (
            "Routes",
            &[
                ("a R", "add / rename"),
                ("d", "dates: sat to mon"),
                ("e", "notes, tracked: post-trip"),
                ("D t T", "done / activity / group"),
                ("x", "remove, a view: its track"),
                (":import", "GPX file into the view"),
                ("o b  o a", "brouter / Outdooractive"),
                ("/ esc", "filter name, town / clear"),
                ("tab", "view both/planned/tracked"),
                ("M S", "merge / split view track"),
                ("g m", "map: OSM/basemap/CyclOSM"),
                ("g a  g l", "areas / legend on the map"),
                ("r", "fetch areas, POIs again"),
            ],
        ),
        (
            "Links",
            &[
                ("p", "copy a packing list"),
                ("g p", "packing list in Gear"),
                ("g w  g t", "weather / trips, search"),
                ("o A", "change Outdooractive url"),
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
    fn the_help_names_the_view_key() {
        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 26)).unwrap();
        terminal.draw(draw).unwrap();
        let text = frame::buffer::joined(terminal.backend().buffer());
        assert!(text.contains("Routes keys"), "{text}");
        assert!(text.contains("view both/planned/tracked"), "{text}");
        assert!(text.contains("map: OSM/basemap/CyclOSM"), "{text}");
        assert!(text.contains("copy a packing list"), "{text}");
        assert!(text.contains("weather / trips, search"), "{text}");
        assert!(text.contains("brouter / Outdooractive"), "{text}");
        assert!(text.contains("change Outdooractive url"), "{text}");
        assert!(text.contains("add/edit/remove/move link"), "{text}");
        assert!(text.contains("POI in Google Maps"), "{text}");
        assert!(text.contains("focus a box, h: the list"), "{text}");
        assert!(text.contains("enter a box / leave it"), "{text}");
        assert!(text.contains("map: pan / zoom / fit"), "{text}");
        assert!(text.contains("POIs, links: move/open"), "{text}");
        assert!(text.contains("fetch areas, POIs again"), "{text}");
        assert!(text.contains("D t T"), "{text}");
        assert!(text.contains("done / activity / group"), "{text}");
        assert!(text.contains(":import"), "{text}");
        assert!(text.contains("GPX file into the view"), "{text}");
        assert!(text.contains("select, drag: pan map"), "{text}");
    }
}
