//! The glyph slot: each Nerd Font glyph has an empty cell after it: the flag column, the icons
//! of the entries and of the header, and the flags row of the header.

use super::*;
use crate::tui::picker::is_glyph;

/// Every glyph on the screen with the cell after it: that cell must be empty.
fn assert_free_slots(terminal: &Terminal<TestBackend>) -> usize {
    let buffer = terminal.backend().buffer();
    let mut glyphs = 0;
    for y in 0..buffer.area.height {
        for x in 0..buffer.area.width {
            if !is_glyph(buffer[(x, y)].symbol()) {
                continue;
            }
            glyphs += 1;
            if x + 1 < buffer.area.width {
                assert_eq!(
                    buffer[(x + 1, y)].symbol(),
                    " ",
                    "text starts after the glyph at {x},{y}{}",
                    shown(terminal)
                );
            }
        }
    }
    glyphs
}

#[test]
fn no_text_starts_in_the_cell_after_a_glyph() {
    for layout in LAYOUTS {
        for (width, height) in SIZES {
            let mut app = content_app(Selection::List(ListId(1)));
            // Without the note, every row with a glyph fits the smallest size.
            app.library.lists[0].description.clear();
            app.panes = frame::Panes::new(layout, true);
            let terminal = drawn(&mut app, width, height);
            let glyphs = assert_free_slots(&terminal);
            // The 5 icons of the entries, the icon of the header, at least one flag in the flags
            // row of the header and the flags of the rows that fit.
            assert!(
                glyphs >= 8,
                "{glyphs} glyphs at {width}x{height} {layout:?}{}",
                shown(&terminal)
            );
        }
    }
}

#[test]
fn a_tall_screen_shows_every_glyph_with_its_slot() {
    let mut app = content_app(Selection::List(ListId(1)));
    let terminal = drawn(&mut app, 80, 40);
    // The 7 flags of the rows, the 5 icons of the entries, the icon of the header, the 2 flags
    // that fit the flags row of the header and the 4 glyphs of the tab group.
    assert_eq!(
        assert_free_slots(&terminal),
        7 + 5 + 1 + 2 + 4,
        "{}",
        shown(&terminal)
    );
}

#[test]
fn the_selected_row_keeps_its_glyph_slots() {
    let mut app = content_app(Selection::List(ListId(1)));
    app.apply(Action::Last);
    let terminal = drawn(&mut app, 80, 26);
    // The flags row of the header has room for 2 flags at 80 columns. The tab group has 4 glyphs.
    assert_eq!(assert_free_slots(&terminal), 7 + 5 + 1 + 2 + 4);
}

#[test]
fn the_kind_picker_keeps_the_glyph_slots() {
    let mut app = content_app(Selection::List(ListId(1)));
    // The details have no flag glyph of a row next to the left border of the picker.
    app.list_view = ListView::Details;
    app.apply(Action::Kind);
    let terminal = drawn(&mut app, 80, 26);
    assert!(assert_free_slots(&terminal) >= 10, "{}", shown(&terminal));
}

#[test]
fn the_kind_picker_over_the_list_view_keeps_the_glyph_slots() {
    let mut app = content_app(Selection::List(ListId(1)));
    app.apply(Action::Kind);
    let terminal = drawn(&mut app, 80, 26);
    assert!(assert_free_slots(&terminal) >= 10, "{}", shown(&terminal));
}
