//! The merge of the selected adventure into another one (`:merge`). The user picks the target in
//! the list, then answers a question in the message row. The app has no disk access: the pick
//! returns `Command::MergeOverlap` for the overlap of the lines in the question, an answer returns
//! `Command::Merge`, and the session runs both.

use crossterm::event::KeyEvent;

use crate::{
    model::{Adventure, AdventureId, KeepPlanned},
    tracks::merge::{Overlaps, both_planned},
    tui::{
        frame::{Choice, QuestionView, question_answer},
        routes::{
            app::{App, Command, Overlay},
            keys::Action,
        },
    },
};

/// The question after the pick: the two adventures, if both have a planned track, and the share
/// of the recording on the plan of each choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct MergeAsk {
    pub(crate) from: AdventureId,
    pub(crate) into: AdventureId,
    pub(crate) both_planned: bool,
    pub(crate) overlap: Overlaps,
}

/// The answer keys: `y` and `o`. The draw and the key read them here. `o` counts only when both
/// adventures have a planned track.
const MERGE_KEYS: [char; 2] = ['y', 'o'];

/// The answers with their keys, from the labels of the draw. The first `merge_answer_count`
/// of them count.
pub(crate) const fn merge_answers(labels: [&str; 2]) -> [(char, &str); 2] {
    [(MERGE_KEYS[0], labels[0]), (MERGE_KEYS[1], labels[1])]
}

/// How many answers the question has.
pub(crate) const fn merge_answer_count(both_planned: bool) -> usize {
    if both_planned { 2 } else { 1 }
}

/// The question for the draw and for the key. `answers` come from `merge_answers`, cut to
/// `merge_answer_count`.
pub(crate) const fn merge_question<'a>(
    text: &'a str,
    answers: &'a [(char, &'a str)],
    both_planned: bool,
) -> QuestionView<'a> {
    QuestionView {
        text,
        answers,
        cancel: if both_planned { "cancel" } else { "keep" },
    }
}

impl App {
    /// `true` while the user picks the target or answers the question.
    pub(crate) const fn merging(&self) -> bool {
        matches!(self.overlay, Some(Overlay::Merge(_) | Overlay::MergeAsk(_)))
    }

    /// `true` while the question waits for `y`, `o` or Esc.
    pub(crate) const fn merge_asks(&self) -> bool {
        matches!(self.overlay, Some(Overlay::MergeAsk(_)))
    }

    /// The adventure that goes away, while a merge waits. The list marks it.
    pub(crate) const fn merge_from(&self) -> Option<AdventureId> {
        match self.overlay {
            Some(Overlay::Merge(from)) => Some(from),
            Some(Overlay::MergeAsk(ask)) => Some(ask.from),
            _ => None,
        }
    }

    /// The adventure of an id.
    pub(crate) fn adventure_by_id(&self, id: AdventureId) -> Option<&Adventure> {
        self.adventures.iter().find(|adventure| adventure.id == id)
    }

    /// `:merge`: the selected adventure goes away into the one that the user picks next.
    pub(super) fn start_merge(&mut self) {
        if self.merging {
            self.status.error = Some("A merge runs. Wait for it.".to_owned());
            return;
        }
        let Some(from) = self.selected().map(|adventure| adventure.id) else {
            return;
        };
        self.overlay = Some(Overlay::Merge(from));
    }

    /// A key of the pick. The cursor moves as usual, Enter asks, Esc cancels. Other keys do
    /// nothing, so the pick stays on the list.
    pub(super) fn pick_key(&mut self, from: AdventureId, action: Action) -> Option<Command> {
        match action {
            Action::Quit => return Some(Command::Quit),
            Action::Back => self.overlay = None,
            Action::Enter => return self.ask_merge(from),
            Action::Up
            | Action::Down
            | Action::First
            | Action::Last
            | Action::HalfPageDown
            | Action::HalfPageUp => self.apply_adventures(action),
            _ => {}
        }
        None
    }

    /// Enter on another adventure asks, and the session adds the overlap. Enter on `from`
    /// itself does nothing.
    fn ask_merge(&mut self, from: AdventureId) -> Option<Command> {
        let into = self.selected()?;
        if into.id == from {
            return None;
        }
        let source = self.adventure_by_id(from)?;
        let ask = MergeAsk {
            from,
            into: into.id,
            both_planned: both_planned(source, into),
            overlap: Overlaps::default(),
        };
        self.overlay = Some(Overlay::MergeAsk(ask));
        Some(Command::MergeOverlap {
            from,
            into: ask.into,
        })
    }

    /// The session read the shares of the recording for the open question.
    pub(crate) const fn set_merge_overlap(&mut self, overlap: Overlaps) {
        if let Some(Overlay::MergeAsk(ask)) = &mut self.overlay {
            ask.overlap = overlap;
        }
    }

    /// A key of the question. `y` keeps the planned track of `into`, `o` the one of `from`, if
    /// both have one. Esc cancels. The question stays for every other key.
    pub(crate) fn merge_key(&mut self, key: &KeyEvent) -> Option<Command> {
        let Some(Overlay::MergeAsk(ask)) = self.overlay else {
            return None;
        };
        let answers = merge_answers(["", ""]);
        let count = merge_answer_count(ask.both_planned);
        let view = merge_question("", &answers[..count], ask.both_planned);
        match question_answer(key, &view)? {
            Choice::Cancel => {
                self.overlay = None;
                None
            }
            Choice::Picked(index) => {
                self.overlay = None;
                Some(Command::Merge {
                    from: ask.from,
                    into: ask.into,
                    keep: if index == 0 {
                        KeepPlanned::Into
                    } else {
                        KeepPlanned::From
                    },
                })
            }
        }
    }

    /// Closes the pick or the question of a merge. A prompt that the user opened while the merge
    /// ran stays open.
    pub(crate) fn close_merge_overlay(&mut self) {
        if matches!(self.overlay, Some(Overlay::Merge(_) | Overlay::MergeAsk(_))) {
            self.overlay = None;
        }
    }

    /// After a merge: the new adventures replace the old ones, the shapes of both adventures
    /// drop, and the cursor goes to `into`. A filter that hides `into` clears.
    pub(crate) fn merged(
        &mut self,
        adventures: Vec<Adventure>,
        from: AdventureId,
        into: AdventureId,
    ) {
        self.close_merge_overlay();
        self.adventures = adventures;
        for id in [from, into] {
            self.drop_shapes(id);
        }
        self.refresh_order();
        if !self.show(into) {
            self.set_filter("");
            self.show(into);
        }
        self.reset_details();
        self.focus_adventures();
    }

    /// Puts the cursor on the adventure `id`, if the list shows it.
    pub(super) fn show(&mut self, id: AdventureId) -> bool {
        let Some(index) = (0..self.order.len()).find(|&index| {
            self.adventure_at(index)
                .is_some_and(|adventure| adventure.id == id)
        }) else {
            return false;
        };
        self.select(index);
        true
    }
}
