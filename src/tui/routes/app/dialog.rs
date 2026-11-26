//! The dialogs of the message row in the Routes tab: the one-line prompt, the multi-line draft
//! of the notes, and the question before a removal. Each prompt becomes one edit or one URL.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use jiff::civil::Date;
use tuilibr::text_field::{Edit as TextEdit, TextField, edit_for_key, line_edit_for_key};

use crate::{
    geo::coordinates,
    model::{AdventureId, LinkId, NoteKind, Status, TrackKind},
    tracks::{brouter, file::outdooractive_url},
    tui::{
        frame::{Choice, QuestionView, question_answer},
        routes::{
            app::{App, Command, Overlay},
            dates,
        },
        web::LinkDraft,
    },
};

/// One write of the store. The app builds it, and the session runs it. Each edit names its
/// adventure, so the cursor finds it again after the load.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Edit {
    AddAdventure(String),
    Rename(AdventureId, String),
    Dates(AdventureId, Option<(Date, Date)>),
    Notes(AdventureId, NoteKind, String),
    Status(AdventureId, Status),
    /// Stores the page on outdooractive.com, then opens it.
    Outdooractive(AdventureId, String),
    RemoveAdventure(AdventureId),
    RemoveTrack(AdventureId, TrackKind),
    AddLink(AdventureId, LinkDraft),
    UpdateLink(AdventureId, LinkId, LinkDraft),
    ReorderLink(AdventureId, LinkId, u32),
    RemoveLink(AdventureId, LinkId),
}

impl Edit {
    /// The adventure of the edit. A new adventure has no id before the store writes it.
    pub(crate) const fn adventure(&self) -> Option<AdventureId> {
        match self {
            Self::AddAdventure(_) => None,
            Self::Rename(id, _)
            | Self::Dates(id, _)
            | Self::Notes(id, ..)
            | Self::Status(id, _)
            | Self::Outdooractive(id, _)
            | Self::RemoveAdventure(id)
            | Self::RemoveTrack(id, _)
            | Self::AddLink(id, _)
            | Self::UpdateLink(id, ..)
            | Self::ReorderLink(id, ..)
            | Self::RemoveLink(id, _) => Some(*id),
        }
    }
}

/// What a prompt asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PromptKind {
    NewAdventure,
    Rename(AdventureId),
    Dates(AdventureId),
    Notes(AdventureId, NoteKind),
    NewLink(AdventureId),
    EditLink(AdventureId, LinkId),
    Outdooractive(AdventureId),
    /// `ob` without a track: the coordinates of the start in brouter-web.
    Brouter,
}

impl PromptKind {
    /// The text before the field.
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::NewAdventure => "new adventure: ",
            Self::Rename(_) => "rename: ",
            Self::Dates(_) => "dates (18.5.2026 or 18.5.2026-20.5.2026): ",
            Self::Notes(_, NoteKind::Before) => "notes: ",
            Self::Notes(_, NoteKind::After) => "post-trip notes: ",
            Self::NewLink(_) | Self::EditLink(..) => "link (label url): ",
            Self::Outdooractive(_) => "outdooractive url: ",
            Self::Brouter => "brouter-web at (latitude, longitude): ",
        }
    }

    /// `true` for the notes, the texts with line breaks. They grow in the message row.
    pub(crate) const fn multi_line(self) -> bool {
        matches!(self, Self::Notes(..))
    }
}

/// A text field in the message row: one line, or the multi-line draft of the notes.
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

/// The answers of a removal question, for the draw and for the key.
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

    /// Opens a question that writes `edit` after `y`.
    pub(crate) fn ask(&mut self, text: String, edit: Edit) {
        self.overlay = Some(Overlay::Question(Question { text, edit }));
    }

    /// `true` while a prompt or a question takes the keys.
    pub(crate) const fn in_dialog(&self) -> bool {
        matches!(
            self.overlay,
            Some(Overlay::Prompt(_) | Overlay::Question(_))
        )
    }

    /// A key while a prompt or a question is open. The dialog takes every key, so `q` and `j`
    /// go into it.
    pub(crate) fn dialog_key(&mut self, key: &KeyEvent) -> Option<Command> {
        match self.overlay.take()? {
            Overlay::Prompt(prompt) => self.prompt_key(prompt, key),
            Overlay::Question(question) => self.question_key(question, key),
            overlay => {
                self.overlay = Some(overlay);
                None
            }
        }
    }

    /// Enter writes the text, Esc closes the prompt, and the other keys edit the text. In the
    /// notes, Alt-Enter and Shift-Enter break the line. A bad text closes the prompt with an
    /// error.
    fn prompt_key(&mut self, mut prompt: Prompt, key: &KeyEvent) -> Option<Command> {
        match key.code {
            KeyCode::Esc => None,
            KeyCode::Enter if !breaks_line(prompt.kind, key) => {
                match self.prompt_command(prompt.kind, prompt.field.text()) {
                    Ok(command) => Some(command),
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

    /// The command of the typed text: an edit, or the URL of brouter-web.
    fn prompt_command(&self, kind: PromptKind, typed: &str) -> Result<Command, String> {
        let text = typed.trim();
        let name = || {
            if text.is_empty() {
                Err("the name is empty".to_owned())
            } else {
                Ok(text.to_owned())
            }
        };
        let edit = match kind {
            PromptKind::NewAdventure => Edit::AddAdventure(name()?),
            PromptKind::Rename(id) => Edit::Rename(id, name()?),
            PromptKind::Dates(id) => Edit::Dates(id, dates::parse(text)?),
            PromptKind::Notes(id, note) => Edit::Notes(id, note, text.to_owned()),
            PromptKind::NewLink(id) => Edit::AddLink(id, LinkDraft::parse(text)?),
            PromptKind::EditLink(id, link) => Edit::UpdateLink(id, link, LinkDraft::parse(text)?),
            PromptKind::Outdooractive(id) => {
                let url = outdooractive_url(text)
                    .ok_or("the link must be an http or https page on outdooractive.com")?;
                Edit::Outdooractive(id, url)
            }
            PromptKind::Brouter => {
                let at = coordinates::parse(text).map_err(|error| format!("{error:#}"))?;
                let centre = crate::model::Coordinate {
                    latitude: at.latitude,
                    longitude: at.longitude,
                };
                return Ok(Command::Open(brouter::url(
                    centre,
                    &[],
                    &self.brouter_profile,
                )));
            }
        };
        Ok(Command::Edit(edit))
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
/// Down. Ctrl-G goes to the session, which opens the editor.
fn prompt_edit(kind: PromptKind, key: &KeyEvent) -> Option<TextEdit> {
    if breaks_line(kind, key) {
        return Some(TextEdit::Newline);
    }
    if kind.multi_line() {
        return edit_for_key(key).filter(|edit| *edit != TextEdit::OpenEditor);
    }
    line_edit_for_key(key)
}
