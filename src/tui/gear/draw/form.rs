//! The item form: a box in the middle of the screen with one row per field.

use ratatui::{
    Frame,
    layout::Rect,
    style::Style,
    text::{Line, Span},
    widgets::Paragraph,
};

use crate::model::ClosetPlace;
use crate::tui::gear::{
    app::{App, FormField, ItemForm},
    frame::{self, DIALOG_FRAME_ROWS, Rows, TextFieldView},
};

/// The widest form. A narrow screen gets a narrower box.
const FORM_WIDTH: u16 = 60;
/// The label column: the longest label and two cells of space.
const LABEL_WIDTH: usize = 13;
const HINT: &str = "tab next · ^s save · ^g editor · esc cancel";

/// Draws `form` in the middle of `area`. The label of the field with the focus takes the accent.
pub(super) fn draw_form(frame: &mut Frame<'_>, app: &App, form: &ItemForm, area: Rect) {
    let rows = u16::try_from(FormField::ALL.len()).unwrap_or(u16::MAX);
    let size = (FORM_WIDTH, rows + DIALOG_FRAME_ROWS);
    let inner = frame::dialog_box(frame, area, form.title(), size, Some(HINT));
    for (field, y) in FormField::ALL.into_iter().zip(inner.y..inner.bottom()) {
        let row = Rect {
            y,
            height: 1,
            ..inner
        };
        let focused = field == form.field;
        let label = Span::styled(
            format!("{:<LABEL_WIDTH$}", field.label()),
            if focused {
                frame::accent_bold()
            } else {
                frame::dim()
            },
        );
        if let Some(text) = form.text_field(field) {
            let view = TextFieldView {
                field: text,
                prefix: label,
                suffix: Span::raw(""),
                style: Style::new(),
                cursor: focused && form.picker.is_none(),
                rows: Rows::One,
            };
            frame::draw_text_field(frame, row, &view);
        } else {
            let line = Line::from(vec![label, category_span(app, form, focused)]);
            frame.render_widget(Paragraph::new(line), row);
        }
    }
}

/// The name of the closet category. A new one says so, and the focus shows the key.
fn category_span(app: &App, form: &ItemForm, focused: bool) -> Span<'static> {
    let name = app.closet_place_name(&form.closet_category);
    let new = if matches!(form.closet_category, ClosetPlace::New(_)) {
        " (new)"
    } else {
        ""
    };
    let key = if focused { "  enter: pick" } else { "" };
    Span::raw(format!("{name}{new}{key}"))
}
