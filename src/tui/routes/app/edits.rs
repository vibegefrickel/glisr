//! The edits of an adventure: `a` adds one, `R` or `:rename` renames it, `d` sets its dates, `e`
//! drafts its notes, `D` toggles its status, `t` cycles its activity, `:group` toggles its group,
//! `x` removes it after `y` or one of its tracks after `p` or `t`, and `:split` moves the track
//! of `p` or `t` into a new adventure after `y`. `oa` and `ob` open the planners, and `oA`
//! changes the page on Outdooractive. After the store writes an edit, the app takes the new
//! adventures and puts the cursor on the edited one, or on the new one of a split.

use crate::{
    model::{Adventure, AdventureId, NoteKind, Status, TrackKind},
    tracks::{brouter, split},
    tui::routes::{
        app::{
            App, Command,
            dialog::{Edit, PromptKind, QuestionKind},
        },
        dates,
        keys::Action,
    },
};

impl App {
    /// A key of an edit or of a planner. Inside the links, the link keys come first
    /// (`App::box_key`).
    pub(super) fn edit_key(&mut self, action: Action) -> Option<Command> {
        if action == Action::Add {
            self.prompt(PromptKind::NewAdventure, "");
            return None;
        }
        let adventure = self.selected()?.clone();
        let id = adventure.id;
        match action {
            Action::Rename => self.prompt(PromptKind::Rename(id), &adventure.name),
            Action::Dates => {
                let text = dates::ranges_text(&adventure.ranges());
                self.prompt(PromptKind::Dates(id), &text);
            }
            Action::Edit => self.note_prompt(id, NoteKind::Before),
            Action::ToggleStatus => {
                let status = match adventure.status {
                    Status::Planned => Status::Done,
                    Status::Done => Status::Planned,
                };
                return Some(Command::Edit(Edit::Status(id, status)));
            }
            Action::NextActivity => {
                return Some(Command::Edit(Edit::Activity(id, adventure.activity.next())));
            }
            Action::ToggleGroup => return Some(Command::Edit(Edit::Group(id, !adventure.group))),
            Action::Remove => self.ask_remove(&adventure),
            Action::Split => self.ask_split(&adventure),
            Action::OpenOutdooractive => return self.open_outdooractive(&adventure),
            Action::ChangeOutdooractive => {
                let url = adventure.outdooractive_url.as_deref().unwrap_or_default();
                self.prompt(PromptKind::ChangeOutdooractive(id), url);
            }
            Action::OpenBrouter => return self.open_brouter(&adventure),
            _ => {}
        }
        None
    }

    /// `:rename`: the new name renames the selected adventure at once. Without a name, the
    /// prompt of `R` opens.
    pub(crate) fn rename_command(&mut self, name: &str) -> Option<Command> {
        if name.is_empty() {
            return self.edit_key(Action::Rename);
        }
        let id = self.selected()?.id;
        Some(Command::Edit(Edit::Rename(id, name.to_owned())))
    }

    /// `:kind`: the only track of the selected adventure becomes tracked, or planned. With both
    /// tracks or without a track, the message row says why nothing changes.
    pub(crate) fn kind_command(&mut self) -> Option<Command> {
        let adventure = self.selected()?;
        let kinds: Vec<TrackKind> = TrackKind::ALL
            .into_iter()
            .filter(|&kind| adventure.track(kind).is_some())
            .collect();
        let [kind] = kinds[..] else {
            let text = if kinds.is_empty() {
                "no track, so no kind to change"
            } else {
                "both tracks exist: :split one first"
            };
            self.status.error = Some(text.to_owned());
            return None;
        };
        let other = match kind {
            TrackKind::Planned => TrackKind::Tracked,
            TrackKind::Tracked => TrackKind::Planned,
        };
        Some(Command::Edit(Edit::Kind(adventure.id, other)))
    }

    /// Opens the draft of the notes before or after the trip with the stored text.
    pub(super) fn note_prompt(&mut self, id: AdventureId, note: NoteKind) {
        if let Some(stored) = self.stored_notes(id, note) {
            self.prompt(PromptKind::Notes(id, note), &stored);
        }
    }

    /// A failed write of the notes opens the prompt again over the text in the store now. When
    /// another write changed that text after `started`, the field holds it, a blank line and the
    /// draft, so Enter loses neither. Else the field holds the draft alone. A gone adventure
    /// keeps the draft too, for a copy through Ctrl-G.
    pub(crate) fn notes_failed(
        &mut self,
        id: AdventureId,
        note: NoteKind,
        started: &str,
        draft: &str,
    ) {
        let stored = self.stored_notes(id, note).unwrap_or_default();
        let text = if stored.is_empty() || stored == draft || stored == started {
            draft.to_owned()
        } else {
            format!("{stored}\n\n{draft}")
        };
        self.prompt_over(PromptKind::Notes(id, note), &text, stored);
    }

    /// The stored notes of the adventure before or after the trip.
    fn stored_notes(&self, id: AdventureId, note: NoteKind) -> Option<String> {
        let adventure = self.adventure_by_id(id)?;
        Some(match note {
            NoteKind::Before => adventure.notes.clone(),
            NoteKind::After => adventure.post_notes.clone(),
        })
    }

    /// `x`: `y` removes the adventure, `p` or `t` one of its tracks. The question offers only
    /// the keys of the tracks that the adventure has.
    fn ask_remove(&mut self, adventure: &Adventure) {
        let planned = adventure.track(TrackKind::Planned).is_some();
        let tracked = adventure.track(TrackKind::Tracked).is_some();
        let kind = match (planned, tracked) {
            (false, false) => QuestionKind::Edit(Edit::RemoveAdventure(adventure.id)),
            (true, true) => QuestionKind::Remove(adventure.id, None),
            (true, false) => QuestionKind::Remove(adventure.id, Some(TrackKind::Planned)),
            (false, true) => QuestionKind::Remove(adventure.id, Some(TrackKind::Tracked)),
        };
        let text = if planned || tracked {
            format!(
                "remove \"{}\" with its tracks, or one track",
                adventure.name
            )
        } else {
            format!("remove the adventure \"{}\"", adventure.name)
        };
        self.ask(text, kind);
    }

    /// `:split`: `p` or `t` picks the track that moves into a new adventure. An adventure with
    /// one track has nothing to split.
    fn ask_split(&mut self, adventure: &Adventure) {
        if let Some(reason) = split::refusal(adventure) {
            self.status.text = reason;
            return;
        }
        self.ask(
            format!("split a track out of \"{}\"", adventure.name),
            QuestionKind::SplitKind(adventure.id),
        );
    }

    /// The answer `p` or `t` of `:split`: the question of the split with the name of the new
    /// adventure.
    pub(super) fn ask_split_of(&mut self, id: AdventureId, kind: TrackKind) {
        let Some(adventure) = self.adventures.iter().find(|adventure| adventure.id == id) else {
            return;
        };
        let name = split::name(adventure, kind);
        let text = split::question(&adventure.name, kind, &name);
        self.ask(text, QuestionKind::Edit(Edit::Split(id, kind)));
    }

    /// `oa`: opens the stored page. Without a page, a prompt asks for it.
    fn open_outdooractive(&mut self, adventure: &Adventure) -> Option<Command> {
        if let Some(url) = &adventure.outdooractive_url {
            return Some(Command::Open(url.clone()));
        }
        self.prompt(PromptKind::Outdooractive(adventure.id), "");
        None
    }

    /// `ob`: opens brouter-web at the tracks of the adventure. Without a track, a prompt asks
    /// for the coordinates.
    fn open_brouter(&mut self, adventure: &Adventure) -> Option<Command> {
        if let Some(url) = brouter::of_adventure(adventure, &self.brouter_profile) {
            return Some(Command::Open(url));
        }
        self.prompt(PromptKind::Brouter, "");
        None
    }

    /// The store wrote `edit`, and `adventures` is the new state. `added` is the id of a new
    /// adventure. The cursor goes to the edited adventure, or to the new adventure of a split.
    /// After a removal, the cursor stays on the same row, so it lands on a neighbour.
    pub(crate) fn edited(
        &mut self,
        adventures: Vec<Adventure>,
        edit: &Edit,
        added: Option<AdventureId>,
    ) {
        let previous = self.selected().map(|adventure| adventure.id);
        let place = self.inner_place();
        let kept = (self.detail_box, self.in_box, self.detail_scroll);
        let old_name = edit
            .adventure()
            .and_then(|id| self.adventure_by_id(id))
            .map_or_else(String::new, |adventure| adventure.name.clone());
        self.adventures = adventures;
        if let Edit::RemoveAdventure(id)
        | Edit::RemoveTrack(id, _)
        | Edit::Kind(id, _)
        | Edit::Split(id, _) = *edit
        {
            self.drop_shapes(id);
            self.map.reset();
        }
        // SQLite can give the new adventure the id of a removed one, with old shapes.
        let target = match edit {
            Edit::Split(..) => {
                added.inspect(|id| self.drop_shapes(*id));
                added
            }
            _ => edit.adventure().or(added),
        };
        self.refresh_order();
        match target {
            Some(id) if self.adventure_by_id(id).is_some() => {
                self.reveal(id);
                // A new place in the order is still the same adventure, so the details stay.
                // The cascade of a removed track removes its POIs, so the line goes by its stop.
                if previous == Some(id) {
                    (self.detail_box, self.in_box, self.detail_scroll) = kept;
                    self.restore_inner(&place);
                } else {
                    // `select` keeps the details when the index of the cursor stays the same.
                    self.reset_details();
                    self.focus_adventures();
                }
            }
            _ => {
                // The removed adventure leaves its row to the next one, or to the one before it.
                self.reset_details();
                let cursor = self.cursor;
                self.select(cursor);
                self.focus_adventures();
            }
        }
        match *edit {
            Edit::AddLink(..) => {
                let count = self.selected().map_or(0, |adventure| adventure.links.len());
                self.link_cursor = count.saturating_sub(1);
            }
            Edit::UpdateLink(_, link, _) | Edit::ReorderLink(_, link, _) => self.show_link(link),
            _ => {}
        }
        self.status.text = self.edit_notice(edit, &old_name, added);
    }

    /// Puts the cursor on `id`. A filter that hides the adventure clears.
    fn reveal(&mut self, id: AdventureId) {
        if !self.show(id) {
            self.set_filter("");
            self.show(id);
        }
    }

    /// The notice of the message row after an edit.
    fn edit_notice(&self, edit: &Edit, old_name: &str, added: Option<AdventureId>) -> String {
        let name = |id| {
            self.adventure_by_id(id)
                .map_or_else(String::new, |adventure| adventure.name.clone())
        };
        match edit {
            Edit::AddAdventure(name) => format!("added \"{name}\""),
            Edit::Rename(_, name) => format!("renamed \"{old_name}\" to \"{name}\""),
            Edit::Dates(id, _) => {
                let adventure = self.adventure_by_id(*id);
                let dates = adventure.map_or_else(String::new, |adventure| {
                    crate::tui::routes::format::adventure_dates(adventure)
                });
                format!("dates: {dates}")
            }
            Edit::Notes(_, NoteKind::Before, ..) => "notes saved".to_owned(),
            Edit::Notes(_, NoteKind::After, ..) => "post-trip notes saved".to_owned(),
            Edit::Status(id, status) => format!("\"{}\" is {}", name(*id), status.key()),
            Edit::Activity(id, activity) => {
                format!("\"{}\" is a {} trip", name(*id), activity.key())
            }
            Edit::Group(id, group) => {
                let party = if *group { "group" } else { "solo" };
                format!("\"{}\" is a {party} trip", name(*id))
            }
            Edit::Outdooractive(..) | Edit::ChangeOutdooractive(_, Some(_)) => {
                "outdooractive link saved".to_owned()
            }
            Edit::ChangeOutdooractive(_, None) => "outdooractive link removed".to_owned(),
            Edit::RemoveAdventure(_) => format!("removed \"{old_name}\""),
            Edit::Kind(id, kind) => format!("\"{}\" has a {} track now", name(*id), kind.key()),
            Edit::RemoveTrack(_, kind) => {
                format!("removed the {} track of \"{old_name}\"", kind.key())
            }
            Edit::Split(_, kind) => {
                let new_name = added.map_or_else(String::new, name);
                format!(
                    "moved the {} track of \"{old_name}\" into \"{new_name}\"",
                    kind.key()
                )
            }
            Edit::AddLink(..) => "link added".to_owned(),
            Edit::UpdateLink(..) => "link saved".to_owned(),
            Edit::ReorderLink(..) => "link moved".to_owned(),
            Edit::RemoveLink(..) => "link removed".to_owned(),
        }
    }
}
