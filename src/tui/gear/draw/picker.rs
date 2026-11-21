//! The picker: a box over the right pane with the filter line, a rule and up to 10 choices.

use ratatui::{
    Frame,
    layout::Rect,
    style::Style,
    text::{Line, Span},
    widgets::Paragraph,
};
use tuilibr::cells::to_u16;

use crate::tui::gear::{
    app::{App, PICKER_ROWS, Picker, PickerChoice},
    frame::{
        self, DIALOG_FRAME_COLUMNS, DIALOG_FRAME_ROWS, OmniboxView, display_width, lines::rule,
        truncate_width,
    },
};

/// The widest picker. A wider pane leaves the box in its middle.
const PICKER_WIDTH: u16 = 56;
/// The filter line and the rule under it.
const HEAD_ROWS: u16 = 2;
const HINT: &str = "enter take · esc cancel";

/// Draws `picker` in the middle of `area`.
pub(super) fn draw_picker(frame: &mut Frame<'_>, app: &App, picker: &Picker, area: Rect) {
    let choices = app.picker_choices(picker);
    let rows = to_u16(choices.len().clamp(1, PICKER_ROWS));
    let size = (
        PICKER_WIDTH.min(area.width),
        rows + HEAD_ROWS + DIALOG_FRAME_ROWS,
    );
    let inner = frame::dialog_box(frame, area, picker.title(), size, Some(HINT));
    if inner.width < DIALOG_FRAME_COLUMNS || inner.height < HEAD_ROWS {
        return;
    }
    let list = Rect {
        y: inner.y + HEAD_ROWS,
        height: inner.height - HEAD_ROWS,
        ..inner
    };
    draw_choices(frame, picker, &choices, list);
    rule(
        frame.buffer_mut(),
        Rect {
            y: inner.y + 1,
            height: 1,
            ..inner
        },
    );
    let view = OmniboxView::Typed {
        prompt: Span::styled("› ", Style::new().fg(frame::accent())),
        field: &picker.filter,
        right: None,
        cursor: true,
    };
    frame::draw_omnibox(frame, Rect { height: 1, ..inner }, &view);
}

/// One row per choice from the scroll of the picker. The selected one takes the selection
/// style.
fn draw_choices(frame: &mut Frame<'_>, picker: &Picker, choices: &[PickerChoice], area: Rect) {
    if choices.is_empty() {
        let text = Line::styled("no match", frame::dim());
        frame.render_widget(Paragraph::new(text), area);
        return;
    }
    let width = usize::from(area.width);
    let lines: Vec<Line<'_>> = choices
        .iter()
        .enumerate()
        .skip(picker.scroll(usize::from(area.height)))
        .take(usize::from(area.height))
        .map(|(index, choice)| choice_line(choice, width, index == picker.cursor))
        .collect();
    frame.render_widget(Paragraph::new(lines), area);
}

/// The label at the left and the detail at the right edge.
fn choice_line(choice: &PickerChoice, width: usize, selected: bool) -> Line<'static> {
    let detail_width = display_width(&choice.detail);
    let label = truncate_width(&choice.label, width.saturating_sub(detail_width + 1));
    let gap = width.saturating_sub(display_width(&label) + detail_width);
    let line = Line::from(vec![
        Span::raw(label),
        Span::raw(" ".repeat(gap)),
        Span::styled(choice.detail.clone(), frame::secondary(selected, true)),
    ]);
    if selected {
        line.style(frame::selection())
    } else {
        line
    }
}
