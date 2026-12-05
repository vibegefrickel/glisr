//! The dialogs of the message row in the Routes tab: the one-line prompt, the multi-line draft
//! of the notes, and the questions before a removal and of the import. Each prompt becomes one
//! edit, one URL or one import.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use tuilibr::text_field::{Edit as TextEdit, TextField, edit_for_key, line_edit_for_key};

use crate::{
    model::{Activity, AdventureId, DateRange, LinkId, NoteKind, Status, TrackKind},
    tracks::file::outdooractive_url,
    tui::{
        frame::{Choice, QuestionView, question_answer},
        routes::{
            app::{App, Command, Overlay},
            dates, path,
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
    /// The sorted ranges, none to remove the dates.
    Dates(AdventureId, Vec<DateRange>),
    Notes(AdventureId, NoteKind, String),
    Status(AdventureId, Status),
    Activity(AdventureId, Activity),
    /// `true` makes the adventure a group trip, `false` a solo trip.
    Group(AdventureId, bool),
    /// Stores the page on outdooractive.com, then opens it.
    Outdooractive(AdventureId, String),
    /// `oA`: stores another page on outdooractive.com, or removes the page with `None`. Nothing
    /// opens.
    ChangeOutdooractive(AdventureId, Option<String>),
    RemoveAdventure(AdventureId),
    RemoveTrack(AdventureId, TrackKind),
    /// `:kind`: the only track of the adventure gets this kind.
    Kind(AdventureId, TrackKind),
    /// `:split`: moves the track of the kind into a new adventure.
    Split(AdventureId, TrackKind),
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
            | Self::Activity(id, _)
            | Self::Group(id, _)
            | Self::Outdooractive(id, _)
            | Self::ChangeOutdooractive(id, _)
            | Self::RemoveAdventure(id)
            | Self::RemoveTrack(id, _)
            | Self::Kind(id, _)
            | Self::Split(id, _)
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
    /// `oA`: the stored page on outdooractive.com. The empty text removes it.
    ChangeOutdooractive(AdventureId),
    /// `ob` without a track: a place name or the coordinates of the start in brouter-web.
    Brouter,
    /// `:import`: the path of a GPX file for a track of the kind.
    Import(AdventureId, TrackKind),
}

impl PromptKind {
    /// The text before the field.
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::NewAdventure => "new adventure: ",
            Self::Rename(_) => "rename: ",
            Self::Dates(_) => "dates (18.5.2026, next sat, sat to mon, commas between parts): ",
            Self::Notes(_, NoteKind::Before) => "notes: ",
            Self::Notes(_, NoteKind::After) => "post-trip notes: ",
            Self::NewLink(_) | Self::EditLink(..) => "link (label url): ",
            Self::Outdooractive(_) => "outdooractive url: ",
            Self::ChangeOutdooractive(_) => "outdooractive url (empty removes): ",
            Self::Brouter => "brouter-web at (place or latitude, longitude): ",
            Self::Import(_, TrackKind::Planned) => "planned gpx file: ",
            Self::Import(_, TrackKind::Tracked) => "tracked gpx file: ",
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

/// A question in the message row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Question {
    pub(crate) text: String,
    pub(crate) kind: QuestionKind,
}

/// What the answer of a question does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum QuestionKind {
    /// `y` writes the edit, a removal or a split.
    Edit(Edit),
    /// `:import`: `p` or `t` picks the kind of the track.
    ImportKind(AdventureId),
    /// `x` on an adventure with tracks: `y` removes the adventure, `p` or `t` one track. With
    /// one track, the kind names it, and the question offers only its key.
    Remove(AdventureId, Option<TrackKind>),
    /// `:split`: `p` or `t` picks the track that moves out, then `y` splits.
    SplitKind(AdventureId),
    /// A question of the import: `y` imports, and `n` or Esc imports nothing.
    Import,
}

impl Question {
    /// The answers of the question, for the draw and for the key.
    pub(crate) fn view(&self) -> QuestionView<'_> {
        let (answers, cancel): (&'static [(char, &'static str)], _) = match self.kind {
            QuestionKind::Edit(Edit::Split(..)) => (&[('y', "split")], "keep"),
            QuestionKind::Edit(_) => (&[('y', "remove")], "keep"),
            QuestionKind::ImportKind(_) | QuestionKind::SplitKind(_) => {
                (&[('p', "planned"), ('t', "tracked")], "cancel")
            }
            QuestionKind::Remove(_, None) => (
                &[('y', "adventure"), ('p', "planned"), ('t', "tracked")],
                "keep",
            ),
            QuestionKind::Remove(_, Some(TrackKind::Planned)) => {
                (&[('y', "adventure"), ('p', "planned")], "keep")
            }
            QuestionKind::Remove(_, Some(TrackKind::Tracked)) => {
                (&[('y', "adventure"), ('t', "tracked")], "keep")
            }
            QuestionKind::Import => (&[('y', "yes"), ('n', "no")], "no"),
        };
        QuestionView {
            text: &self.text,
            answers,
            cancel,
        }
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

    /// Opens a question of `kind`.
    pub(crate) fn ask(&mut self, text: String, kind: QuestionKind) {
        self.overlay = Some(Overlay::Question(Question { text, kind }));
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

    /// The command of the typed text: an edit, the URL of brouter-web or a place search.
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
            PromptKind::Dates(id) => Edit::Dates(id, dates::parse_ranges(text, self.today())?),
            PromptKind::Notes(id, note) => Edit::Notes(id, note, text.to_owned()),
            PromptKind::NewLink(id) => Edit::AddLink(id, LinkDraft::parse(text)?),
            PromptKind::EditLink(id, link) => Edit::UpdateLink(id, link, LinkDraft::parse(text)?),
            PromptKind::Outdooractive(id) => Edit::Outdooractive(id, outdooractive_page(text)?),
            PromptKind::ChangeOutdooractive(id) => {
                let url = if text.is_empty() {
                    None
                } else {
                    Some(outdooractive_page(text)?)
                };
                Edit::ChangeOutdooractive(id, url)
            }
            PromptKind::Brouter => return self.brouter_command(text),
            PromptKind::Import(id, kind) => {
                let file = path::parse(typed, self.home.as_deref())?;
                return Ok(Command::Import { id, kind, file });
            }
        };
        Ok(Command::Edit(edit))
    }

    /// An answer of the question closes it, and Esc cancels it. The question stays for every
    /// other key.
    fn question_key(&mut self, question: Question, key: &KeyEvent) -> Option<Command> {
        let Some(choice) = question_answer(key, &question.view()) else {
            self.overlay = Some(Overlay::Question(question));
            return None;
        };
        let picked = match choice {
            Choice::Picked(index) => question.view().answers.get(index).map(|&(key, _)| key),
            Choice::Cancel => None,
        };
        let kind = match picked {
            Some('p') => TrackKind::Planned,
            _ => TrackKind::Tracked,
        };
        match (question.kind, choice) {
            (QuestionKind::Edit(edit), Choice::Picked(_)) => Some(Command::Edit(edit)),
            (
                QuestionKind::Edit(_)
                | QuestionKind::ImportKind(_)
                | QuestionKind::Remove(..)
                | QuestionKind::SplitKind(_),
                Choice::Cancel,
            ) => None,
            (QuestionKind::ImportKind(id), Choice::Picked(_)) => {
                self.ask_file(id, kind);
                None
            }
            (QuestionKind::SplitKind(id), Choice::Picked(_)) => {
                self.ask_split_of(id, kind);
                None
            }
            (QuestionKind::Remove(id, _), Choice::Picked(_)) => {
                let edit = if picked == Some('y') {
                    Edit::RemoveAdventure(id)
                } else {
                    Edit::RemoveTrack(id, kind)
                };
                Some(Command::Edit(edit))
            }
            (QuestionKind::Import, Choice::Picked(index)) => {
                Some(Command::ImportAnswer(index == 0))
            }
            (QuestionKind::Import, Choice::Cancel) => Some(Command::ImportAnswer(false)),
        }
    }
}

/// The checked page on outdooractive.com, for `oa` and `oA`.
fn outdooractive_page(text: &str) -> Result<String, String> {
    outdooractive_url(text)
        .ok_or_else(|| "the link must be an http or https page on outdooractive.com".to_owned())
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
