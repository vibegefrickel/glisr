//! The keys and the label of a prompt in the message row, for the Gear tab and the Routes tab,
//! and the question before a removal, for the Gear tab and the Weather tab.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::text::Span;
use tuilibr::text_field::{Edit as TextEdit, edit_for_key, line_edit_for_key};

use crate::tui::frame::{self, QuestionView};

/// `true` when `key` is Enter with Alt or Shift in a multi-line prompt.
pub(crate) fn breaks_line(multi_line: bool, key: &KeyEvent) -> bool {
    multi_line
        && key.code == KeyCode::Enter
        && key
            .modifiers
            .intersects(KeyModifiers::ALT | KeyModifiers::SHIFT)
}

/// The edit of the text that `key` means. A multi-line prompt also takes the line break, Up and
/// Down. Ctrl-G goes to the session, which opens the editor.
pub(crate) fn prompt_edit(multi_line: bool, key: &KeyEvent) -> Option<TextEdit> {
    if breaks_line(multi_line, key) {
        return Some(TextEdit::Newline);
    }
    if multi_line {
        return edit_for_key(key).filter(|edit| *edit != TextEdit::OpenEditor);
    }
    line_edit_for_key(key)
}

/// The text before the field of a prompt. A bad text keeps the prompt open, and the message row
/// has one row, so the error takes the place of `label` until the next key clears it.
pub(crate) fn label(label: &'static str, error: Option<&str>) -> Span<'static> {
    error.map_or_else(
        || Span::raw(label),
        |error| Span::styled(format!("{error}: "), frame::alert()),
    )
}

/// The answers of the question before a removal, for the draw and for the key.
pub(crate) const fn remove_question(text: &str) -> QuestionView<'_> {
    QuestionView {
        text,
        answers: &[('y', "remove")],
        cancel: "keep",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_multi_line_prompt_breaks_the_line_and_hands_on_ctrl_g() {
        let alt_enter = KeyEvent::new(KeyCode::Enter, KeyModifiers::ALT);
        let shift_enter = KeyEvent::new(KeyCode::Enter, KeyModifiers::SHIFT);
        let enter = KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE);
        let control_g = KeyEvent::new(KeyCode::Char('g'), KeyModifiers::CONTROL);
        assert!(breaks_line(true, &alt_enter) && breaks_line(true, &shift_enter));
        assert!(!breaks_line(true, &enter) && !breaks_line(false, &alt_enter));
        assert_eq!(prompt_edit(true, &alt_enter), Some(TextEdit::Newline));
        assert_ne!(prompt_edit(false, &alt_enter), Some(TextEdit::Newline));
        assert_eq!(prompt_edit(true, &control_g), None);
        let letter = KeyEvent::new(KeyCode::Char('a'), KeyModifiers::NONE);
        assert_eq!(prompt_edit(false, &letter), prompt_edit(true, &letter));
    }

    #[test]
    fn an_error_takes_the_place_of_the_label() {
        assert_eq!(label("rename: ", None), Span::raw("rename: "));
        let shown = label("rename: ", Some("the name is empty"));
        assert_eq!(shown.content, "the name is empty: ");
        assert_eq!(shown.style, frame::alert());
    }

    #[test]
    fn the_removal_question_has_one_answer() {
        let view = remove_question("remove the place?");
        assert_eq!(view.text, "remove the place?");
        assert_eq!(view.answers, &[('y', "remove")]);
        assert_eq!(view.cancel, "keep");
    }
}
