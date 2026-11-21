//! The place edits: `R` renames the place, `x` removes it after a `y`, `s` toggles the star, and
//! `J` and `K` move the place in its group. `a` has its own file. The edits change
//! the place list through `App::keep_selection`, so the cursor stays on its place. An edit that
//! the file must keep returns `Command::Save`.

use crossterm::event::{KeyCode, KeyEvent};
use tuilibr::text_field::TextField;

use crate::{
    geo::reverse::ClosestName,
    model::{Place, PlaceId},
    tui::weather::{
        app::{App, Command, Overlay, filter::edit_text},
        frame::{Choice, QuestionView, question_answer},
        keys::Action,
    },
};

/// The answers of the question of `x`, for the draw and for the key.
pub(crate) const fn remove_question(text: &str) -> QuestionView<'_> {
    QuestionView {
        text,
        answers: &[('y', "remove")],
        cancel: "keep",
    }
}

impl App {
    /// The one entry of the edit keys.
    pub(super) fn apply_place_edit(&mut self, action: Action) -> Option<Command> {
        match action {
            Action::Add => self.start_add(),
            Action::Rename => self.start_rename(),
            Action::Remove => self.start_remove(),
            Action::Yes => return self.remove_selected(),
            Action::Star => return self.toggle_star(),
            Action::MoveDown => return self.move_selected(true),
            Action::MoveUp => return self.move_selected(false),
            _ => {}
        }
        None
    }

    /// A key of a dialog: the add, the rename or the question.
    pub(crate) fn dialog_key(&mut self, key: KeyEvent) -> Option<Command> {
        match self.overlay {
            Some(Overlay::Add) => self.add_key(key),
            Some(Overlay::Rename) => self.rename_key(key),
            Some(Overlay::Confirm) => self.confirm_key(&key),
            _ => None,
        }
    }

    /// `R` starts with the name of the place in the field. A place without a name starts empty.
    fn start_rename(&mut self) {
        let Some(place) = self.selected_place() else {
            return;
        };
        self.input = TextField::from(place.name.as_deref().unwrap_or_default());
        self.overlay = Some(Overlay::Rename);
    }

    /// Enter sets the name, and an empty name clears it. The coordinates stay, so the cache stays.
    fn rename_key(&mut self, key: KeyEvent) -> Option<Command> {
        match key.code {
            KeyCode::Esc => self.overlay = None,
            KeyCode::Enter => {
                self.overlay = None;
                let name = self.input.text().trim().to_owned();
                let index = *self.order.get(self.place_cursor)?;
                self.keep_selection(|app| {
                    app.places[index].name = Some(name).filter(|name| !name.is_empty());
                });
                return Some(Command::Save);
            }
            _ => {
                edit_text(&mut self.input, &key);
            }
        }
        None
    }

    /// `x` asks first. Without a place, there is nothing to ask.
    fn start_remove(&mut self) {
        if self.selected_place().is_some() {
            self.overlay = Some(Overlay::Confirm);
        }
    }

    /// The text of the question of `x`.
    pub(crate) fn remove_text(&self) -> String {
        let title = self.selected_place().map(Place::title);
        format!("remove {}", title.unwrap_or_default())
    }

    /// Only `y` removes. Esc keeps the place. The question stays for every other key.
    fn confirm_key(&mut self, key: &KeyEvent) -> Option<Command> {
        match question_answer(key, &remove_question("")) {
            Some(Choice::Picked(_)) => self.apply_place_edit(Action::Yes),
            Some(Choice::Cancel) => {
                self.overlay = None;
                None
            }
            None => None,
        }
    }

    /// `y` removes the selected place after the question. Else it does nothing.
    fn remove_selected(&mut self) -> Option<Command> {
        if self.overlay != Some(Overlay::Confirm) {
            return None;
        }
        self.overlay = None;
        let place = self.selected_place()?;
        let (id, title) = (place.id(), place.title());
        self.keep_selection(|app| app.places.retain(|known| known.id() != id));
        self.forecasts.remove(&id);
        self.first_day = 0;
        if self.places.is_empty() {
            self.focus_places();
        }
        self.status.text = format!("removed {title}");
        Some(Command::Removed(id))
    }

    /// `s` moves the place to the other group. The cursor follows it.
    fn toggle_star(&mut self) -> Option<Command> {
        let index = *self.order.get(self.place_cursor)?;
        self.keep_selection(|app| app.places[index].starred ^= true);
        Some(Command::Save)
    }

    /// `J` and `K` swap the place with its neighbor in the list, if the neighbor is in the
    /// same group. At the end of a group, nothing happens. While a filter is active, the
    /// neighbor can sit far away in the file, so the keys do nothing.
    fn move_selected(&mut self, down: bool) -> Option<Command> {
        if !self.filter.is_empty() {
            return None;
        }
        let from = self.place_cursor;
        let to = if down { from + 1 } else { from.checked_sub(1)? };
        let (&first, &second) = (self.order.get(from)?, self.order.get(to)?);
        if (from < self.starred) != (to < self.starred) {
            return None;
        }
        self.keep_selection(|app| app.places.swap(first, second));
        Some(Command::Save)
    }

    /// The closest name of a place that was added by coordinates. A place that has a name
    /// already (the user renamed it while the lookup ran) or that left the list keeps its state.
    pub(crate) fn name_found(
        &mut self,
        id: &PlaceId,
        result: Result<ClosestName, String>,
    ) -> Option<Command> {
        let index = self.places.iter().position(|place| place.id() == *id)?;
        if self.places[index].name.is_some() {
            return None;
        }
        match result {
            Ok(closest) => {
                self.keep_selection(|app| closest.name_place(&mut app.places[index]));
                Some(Command::Save)
            }
            Err(error) => {
                let coordinates = self.places[index].coordinates();
                self.status.text =
                    format!("No name for {coordinates}: {error}. The title is the coordinates.");
                None
            }
        }
    }
}
