//! The dialogs of the message row: the one-line prompt for a name, the multi-line draft of a
//! description, and the question before a removal. The picker and the item form have their own
//! modules.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use tuilibr::text_field::{Edit as TextEdit, TextField, edit_for_key, line_edit_for_key};

use crate::{
    model::{CategoryId, ClosetCategoryId, LinkId, ListId},
    tui::gear::{
        app::{
            App, Command, Overlay,
            edit::{Edit, LinkDraft},
        },
        frame::{Choice, QuestionView, question_answer},
    },
};

/// What a prompt asks for. Each kind becomes one edit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PromptKind {
    NewList,
    RenameList(ListId),
    DescribeList(ListId),
    NewCategory(ListId),
    RenameCategory(CategoryId),
    NewClosetCategory,
    RenameClosetCategory(ClosetCategoryId),
    NewLink(ListId),
    EditLink(LinkId),
}

impl PromptKind {
    /// The text before the field.
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::NewList => "new list: ",
            Self::NewCategory(_) => "new category: ",
            Self::NewClosetCategory => "new closet category: ",
            Self::RenameList(_) | Self::RenameCategory(_) | Self::RenameClosetCategory(_) => {
                "rename: "
            }
            Self::DescribeList(_) => "description: ",
            Self::NewLink(_) | Self::EditLink(_) => "link (label url): ",
        }
    }

    /// `true` for the description, the one text with line breaks. It grows in the message row
    /// as the draft of schnattr does.
    pub(crate) const fn multi_line(self) -> bool {
        matches!(self, Self::DescribeList(_))
    }

    /// The edit of the typed text. Every kind except the description and the links needs a
    /// name. A link needs a web URL.
    fn edit(self, typed: &str) -> Result<Edit, &'static str> {
        let text = typed.trim().to_owned();
        let free = matches!(
            self,
            Self::DescribeList(_) | Self::NewLink(_) | Self::EditLink(_)
        );
        if text.is_empty() && !free {
            return Err("the name is empty");
        }
        Ok(match self {
            Self::NewList => Edit::AddList(text),
            Self::RenameList(id) => Edit::RenameList(id, text),
            Self::DescribeList(id) => Edit::DescribeList(id, text),
            Self::NewCategory(list) => Edit::AddCategory(list, text),
            Self::RenameCategory(id) => Edit::RenameCategory(id, text),
            Self::NewClosetCategory => Edit::AddClosetCategory(text),
            Self::RenameClosetCategory(id) => Edit::RenameClosetCategory(id, text),
            Self::NewLink(list) => Edit::AddLink(list, LinkDraft::parse(typed)?),
            Self::EditLink(id) => Edit::UpdateLink(id, LinkDraft::parse(typed)?),
        })
    }
}

/// A text field in the message row: one line, or the multi-line draft of a description.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Prompt {
    pub(crate) kind: PromptKind,
    pub(crate) field: TextField,
}

/// A question in the message row. `y` writes the edit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Question {
    pub(crate) text: String,
    pub(crate) edit: Edit,
}

/// The answers of every question of glisr, for the draw and for the key.
pub(crate) const fn remove_question(text: &str) -> QuestionView<'_> {
    QuestionView {
        text,
        answers: &[('y', "remove")],
        cancel: "keep",
    }
}

impl App {
    /// Opens a prompt with `text` in the field and the cursor at its end.
    pub(crate) fn prompt(&mut self, kind: PromptKind, text: &str) {
        self.overlay = Some(Overlay::Prompt(Prompt {
            kind,
            field: TextField::from(text),
        }));
    }

    /// A key while a dialog is open. The dialog takes every key, so `q` and `j` go into it.
    pub(crate) fn dialog_key(&mut self, key: KeyEvent) -> Option<Command> {
        match self.overlay.take()? {
            Overlay::Prompt(prompt) => self.prompt_key(prompt, &key),
            Overlay::Question(question) => self.question_key(question, &key),
            Overlay::Picker(picker) => self.picker_key(picker, &key),
            Overlay::Form(form) => self.form_key(form, &key),
            overlay @ (Overlay::Filter
            | Overlay::Help
            | Overlay::Command(_)
            | Overlay::Commands) => {
                self.overlay = Some(overlay);
                None
            }
        }
    }

    /// Enter writes the text, Esc closes the prompt, and the other keys edit the text. In the
    /// description, Alt-Enter and Shift-Enter break the line. An empty name or a closet category
    /// name that exists closes the prompt with an error.
    fn prompt_key(&mut self, mut prompt: Prompt, key: &KeyEvent) -> Option<Command> {
        match key.code {
            KeyCode::Esc => None,
            KeyCode::Enter if !breaks_line(prompt.kind, key) => {
                let checked = prompt
                    .kind
                    .edit(prompt.field.text())
                    .map_err(str::to_owned)
                    .and_then(|edit| self.closet_name_taken(&edit).map_or(Ok(edit), Err));
                match checked {
                    Ok(edit) => Some(Command::Edit(edit)),
                    Err(error) => {
                        self.status.error = Some(error);
                        None
                    }
                }
            }
            _ => {
                if let Some(edit) = prompt_edit(prompt.kind, key) {
                    prompt.field.edit_text(edit);
                }
                self.overlay = Some(Overlay::Prompt(prompt));
                None
            }
        }
    }

    /// Only `y` writes the edit. Esc closes the question. The question stays for every other
    /// key.
    fn question_key(&mut self, question: Question, key: &KeyEvent) -> Option<Command> {
        match question_answer(key, &remove_question(&question.text)) {
            Some(Choice::Picked(_)) => Some(Command::Edit(question.edit)),
            Some(Choice::Cancel) => None,
            None => {
                self.overlay = Some(Overlay::Question(question));
                None
            }
        }
    }
}

/// `true` when `key` is Enter with Alt or Shift in a multi-line prompt.
fn breaks_line(kind: PromptKind, key: &KeyEvent) -> bool {
    kind.multi_line()
        && key.code == KeyCode::Enter
        && key
            .modifiers
            .intersects(KeyModifiers::ALT | KeyModifiers::SHIFT)
}

/// The edit of the text that `key` means. A multi-line prompt also takes the line break, Up and
/// Down. glisr has no editor for Ctrl-G yet.
fn prompt_edit(kind: PromptKind, key: &KeyEvent) -> Option<TextEdit> {
    if breaks_line(kind, key) {
        return Some(TextEdit::Newline);
    }
    if kind.multi_line() {
        return edit_for_key(key).filter(|edit| *edit != TextEdit::OpenEditor);
    }
    line_edit_for_key(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_prompt_has_its_label_and_only_the_description_has_line_breaks() {
        let kinds = [
            (PromptKind::NewList, "new list: "),
            (PromptKind::NewCategory(ListId(1)), "new category: "),
            (PromptKind::NewClosetCategory, "new closet category: "),
            (PromptKind::RenameList(ListId(1)), "rename: "),
            (PromptKind::RenameCategory(CategoryId(1)), "rename: "),
            (
                PromptKind::RenameClosetCategory(ClosetCategoryId(1)),
                "rename: ",
            ),
            (PromptKind::DescribeList(ListId(1)), "description: "),
            (PromptKind::NewLink(ListId(1)), "link (label url): "),
            (PromptKind::EditLink(LinkId(1)), "link (label url): "),
        ];
        for (kind, label) in kinds {
            assert_eq!(kind.label(), label);
            assert_eq!(
                kind.multi_line(),
                matches!(kind, PromptKind::DescribeList(_))
            );
        }
    }
}
