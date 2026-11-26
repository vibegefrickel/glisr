//! The picker of `PLAN.md`: a box over the right pane with the filter line, a rule and up to 10
//! choices. Every letter goes into the filter, as in fzf. The pickers of the Gear tab and the
//! list picker of the Routes tab share the keys and the look from here.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{
    Frame,
    layout::Rect,
    style::Style,
    text::{Line, Span},
    widgets::Paragraph,
};
use tuilibr::{
    cells::to_u16,
    text_field::{TextField, line_edit_for_key},
};

use crate::tui::frame::{
    self, DIALOG_FRAME_COLUMNS, DIALOG_FRAME_ROWS, OmniboxView, display_width, lines::rule,
    truncate_width,
};

/// The picker shows at most this many choices. The filter narrows a longer list.
pub(crate) const PICKER_ROWS: usize = 10;
/// The widest picker. A wider pane leaves the box in its middle.
const PICKER_WIDTH: u16 = 56;
/// The filter line and the rule under it.
const HEAD_ROWS: u16 = 2;
const HINT: &str = "enter take · esc cancel";

/// A choice with its texts for the draw and what it picks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PickerChoice<P> {
    pub(crate) label: String,
    /// The text at the right edge, for example a weight. Empty for a plain choice.
    pub(crate) detail: String,
    pub(crate) pick: P,
}

impl<P> PickerChoice<P> {
    /// A choice without a detail.
    pub(crate) fn plain(label: &str, pick: P) -> Self {
        Self {
            label: label.to_owned(),
            detail: String::new(),
            pick,
        }
    }
}

/// What a key did to the filter and the cursor of a picker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PickerKey {
    /// The picker stays open, with a new cursor or filter.
    Stay,
    /// Enter: the choice under the cursor.
    Take,
    /// Esc.
    Close,
}

/// `↓` `↑`, `Ctrl-j` `Ctrl-k` and `Ctrl-n` `Ctrl-p` move the cursor over `count` choices, Enter
/// takes and Esc closes. The other keys edit the filter, and a new filter puts the cursor on the
/// first choice.
pub(crate) fn picker_key(
    filter: &mut TextField,
    cursor: &mut usize,
    count: usize,
    key: &KeyEvent,
) -> PickerKey {
    let control = key.modifiers.contains(KeyModifiers::CONTROL);
    let last = count.saturating_sub(1);
    match key.code {
        KeyCode::Esc => return PickerKey::Close,
        KeyCode::Enter => return PickerKey::Take,
        KeyCode::Char('j' | 'n') if control => *cursor = (*cursor + 1).min(last),
        KeyCode::Down => *cursor = (*cursor + 1).min(last),
        KeyCode::Char('k' | 'p') if control => *cursor = cursor.saturating_sub(1),
        KeyCode::Up => *cursor = cursor.saturating_sub(1),
        _ => {
            if line_edit_for_key(key).is_some_and(|edit| filter.edit_text(edit)) {
                *cursor = 0;
            }
        }
    }
    PickerKey::Stay
}

/// The first choice on the screen when `rows` choices fit, so that the cursor stays in the rows
/// of the box. A short pane gives the box fewer than `PICKER_ROWS` rows.
pub(crate) const fn picker_scroll(cursor: usize, rows: usize) -> usize {
    cursor.saturating_sub(rows.saturating_sub(1))
}

/// `true` when `filter`, trimmed and in lower case, is part of `text` in lower case.
pub(crate) fn filter_matches(filter: &TextField, text: &str) -> bool {
    text.to_lowercase()
        .contains(&filter.text().trim().to_lowercase())
}

/// The open picker as the draw needs it.
pub(crate) struct PickerView<'a, P> {
    pub(crate) title: &'a str,
    pub(crate) filter: &'a TextField,
    pub(crate) cursor: usize,
    pub(crate) choices: &'a [PickerChoice<P>],
}

/// Draws the picker in the middle of `area`.
pub(crate) fn draw_picker<P>(frame: &mut Frame<'_>, view: &PickerView<'_, P>, area: Rect) {
    let rows = to_u16(view.choices.len().clamp(1, PICKER_ROWS));
    let size = (
        PICKER_WIDTH.min(area.width),
        rows + HEAD_ROWS + DIALOG_FRAME_ROWS,
    );
    let inner = frame::dialog_box(frame, area, view.title, size, Some(HINT));
    if inner.width < DIALOG_FRAME_COLUMNS || inner.height < HEAD_ROWS {
        return;
    }
    let list = Rect {
        y: inner.y + HEAD_ROWS,
        height: inner.height - HEAD_ROWS,
        ..inner
    };
    draw_choices(frame, view, list);
    rule(
        frame.buffer_mut(),
        Rect {
            y: inner.y + 1,
            height: 1,
            ..inner
        },
    );
    let omnibox = OmniboxView::Typed {
        prompt: Span::styled("› ", Style::new().fg(frame::accent())),
        field: view.filter,
        right: None,
        cursor: true,
    };
    frame::draw_omnibox(frame, Rect { height: 1, ..inner }, &omnibox);
}

/// One row per choice from the scroll of the picker. The selected one takes the selection
/// style.
fn draw_choices<P>(frame: &mut Frame<'_>, view: &PickerView<'_, P>, area: Rect) {
    if view.choices.is_empty() {
        let text = Line::styled("no match", frame::dim());
        frame.render_widget(Paragraph::new(text), area);
        return;
    }
    let width = usize::from(area.width);
    let rows = usize::from(area.height);
    let lines: Vec<Line<'_>> = view
        .choices
        .iter()
        .enumerate()
        .skip(picker_scroll(view.cursor, rows))
        .take(rows)
        .map(|(index, choice)| choice_line(choice, width, index == view.cursor))
        .collect();
    frame.render_widget(Paragraph::new(lines), area);
}

/// The label at the left and the detail at the right edge.
fn choice_line<P>(choice: &PickerChoice<P>, width: usize, selected: bool) -> Line<'static> {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn press(code: KeyCode, modifiers: KeyModifiers) -> KeyEvent {
        KeyEvent::new(code, modifiers)
    }

    #[test]
    fn the_keys_move_the_cursor_inside_the_choices() {
        let mut filter = TextField::default();
        let mut cursor = 0;
        let mut step = |code, modifiers| {
            let result = picker_key(&mut filter, &mut cursor, 3, &press(code, modifiers));
            (result, cursor)
        };
        assert_eq!(
            step(KeyCode::Down, KeyModifiers::NONE),
            (PickerKey::Stay, 1)
        );
        assert_eq!(
            step(KeyCode::Char('j'), KeyModifiers::CONTROL),
            (PickerKey::Stay, 2)
        );
        assert_eq!(
            step(KeyCode::Char('n'), KeyModifiers::CONTROL),
            (PickerKey::Stay, 2)
        );
        assert_eq!(step(KeyCode::Up, KeyModifiers::NONE), (PickerKey::Stay, 1));
        assert_eq!(
            step(KeyCode::Char('p'), KeyModifiers::CONTROL),
            (PickerKey::Stay, 0)
        );
        assert_eq!(
            step(KeyCode::Char('k'), KeyModifiers::CONTROL),
            (PickerKey::Stay, 0)
        );
        assert_eq!(
            step(KeyCode::Enter, KeyModifiers::NONE),
            (PickerKey::Take, 0)
        );
        assert_eq!(
            step(KeyCode::Esc, KeyModifiers::NONE),
            (PickerKey::Close, 0)
        );
    }

    #[test]
    fn a_letter_goes_into_the_filter_and_puts_the_cursor_on_the_first_choice() {
        let mut filter = TextField::default();
        let mut cursor = 2;
        let key = press(KeyCode::Char('j'), KeyModifiers::NONE);
        assert_eq!(
            picker_key(&mut filter, &mut cursor, 3, &key),
            PickerKey::Stay
        );
        assert_eq!((filter.text(), cursor), ("j", 0));
        assert!(filter_matches(&filter, "Jacket"));
        assert!(!filter_matches(&filter, "Stove"));
        // A key that edits nothing keeps the cursor.
        cursor = 1;
        let key = press(KeyCode::F(2), KeyModifiers::NONE);
        picker_key(&mut filter, &mut cursor, 3, &key);
        assert_eq!(cursor, 1);
    }

    #[test]
    fn the_scroll_keeps_the_cursor_in_the_rows() {
        assert_eq!(picker_scroll(0, PICKER_ROWS), 0);
        assert_eq!(picker_scroll(9, PICKER_ROWS), 0);
        assert_eq!(picker_scroll(9, 4), 6, "a short pane shows 4 choices");
        assert_eq!(picker_scroll(12, PICKER_ROWS), 3);
        assert_eq!(picker_scroll(12, 0), 12);
    }

    #[test]
    fn a_plain_choice_has_no_detail() {
        let choice = PickerChoice::plain("Stove", 7);
        assert_eq!(
            (choice.label.as_str(), choice.detail.as_str()),
            ("Stove", "")
        );
        assert_eq!(choice.pick, 7);
    }
}
