//! The picker of the Gear tab: the box of `tui::picker` with the choices of the app.

use ratatui::{Frame, layout::Rect};

use crate::tui::{
    gear::app::{App, Picker},
    picker::{PickerView, draw_picker as draw_box},
};

/// Draws `picker` in the middle of `area`.
pub(super) fn draw_picker(frame: &mut Frame<'_>, app: &App, picker: &Picker, area: Rect) {
    let choices = app.picker_choices(picker);
    let view = PickerView {
        title: picker.title(),
        filter: &picker.filter,
        cursor: picker.cursor,
        choices: &choices,
    };
    draw_box(frame, &view, area);
}
