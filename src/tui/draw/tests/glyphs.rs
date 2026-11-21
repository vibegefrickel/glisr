//! The glyph slot: each Nerd Font glyph of the flag column has an empty cell after it.

use super::*;
use crate::model::ListId;

/// The Private Use Areas, where the Nerd Font glyphs live. The `nf-md` set is in the
/// supplementary area A.
fn is_glyph(symbol: &str) -> bool {
    symbol.chars().any(|character| {
        ('\u{e000}'..='\u{f8ff}').contains(&character)
            || ('\u{f0000}'..='\u{ffffd}').contains(&character)
    })
}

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
            app.layout = layout;
            let terminal = drawn(&mut app, width, height);
            let glyphs = assert_free_slots(&terminal);
            assert_eq!(glyphs, 7, "{width}x{height} {layout:?}{}", shown(&terminal));
        }
    }
}

#[test]
fn the_selected_row_keeps_its_glyph_slots() {
    let mut app = content_app(Selection::List(ListId(1)));
    app.apply(Action::Last);
    let terminal = drawn(&mut app, 80, 26);
    assert_eq!(assert_free_slots(&terminal), 7);
}
