//! The links of the Routes tab to the other tabs: the picker of the Packing list box, which links a
//! copy of a template as the packing list of the adventure, and the requests of `gp`, `gw` and
//! `gt`. The loop hands in the packing lists of the Gear tab, and the session hands a request to
//! the loop.

use crossterm::event::KeyEvent;
use tuilibr::text_field::TextField;

use crate::{
    areas::Stamp,
    model::{Adventure, AdventureId, ListId},
    tui::{
        links::{PackingList, start_place},
        picker::{PickerChoice, PickerKey, filter_matches, picker_key},
        routes::app::{App, Command, Overlay},
    },
};

/// The title of the picker of the Packing list box.
pub(crate) const LIST_PICKER_TITLE: &str = "Packing list";

/// One choice of the picker of the Packing list box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ListPick {
    List(ListId),
    /// The last choice of an adventure with a packing list: the link goes away.
    Unlink,
}

/// The open picker of the Packing list box for the packing list of `adventure`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ListPicker {
    pub(crate) adventure: AdventureId,
    pub(crate) filter: TextField,
    /// The index of the selected choice.
    pub(crate) cursor: usize,
}

impl App {
    /// The packing list of `adventure`, if the Gear tab has it. The Gear tab can remove a list
    /// and leave its id in an adventure of this tab. Such an id counts as no link.
    pub(crate) fn packing_list(&self, adventure: &Adventure) -> Option<&PackingList> {
        let id = adventure.list_id?;
        self.lists.iter().find(|list| list.id == id)
    }

    /// The open picker of the Packing list box.
    pub(crate) const fn list_picker(&self) -> Option<&ListPicker> {
        match &self.overlay {
            Some(Overlay::ListPicker(picker)) => Some(picker),
            _ => None,
        }
    }

    /// `i` on the Packing list box: opens the picker of the templates. Without a template and
    /// without a link, a message shows. A linked adventure always gets the picker, so `No packing
    /// list` stays in reach.
    pub(super) fn open_list_picker(&mut self) {
        let Some(adventure) = self.selected() else {
            return;
        };
        let linked = self.packing_list(adventure).is_some();
        if !linked && !self.lists.iter().any(|list| list.template) {
            "No templates yet. :template in the lists of the Gear tab marks one."
                .clone_into(&mut self.status.text);
            return;
        }
        self.overlay = Some(Overlay::ListPicker(ListPicker {
            adventure: adventure.id,
            filter: TextField::default(),
            cursor: 0,
        }));
    }

    /// The templates whose name contains the filter, each with its base weight. An adventure
    /// with a packing list gets the choice that removes the link last.
    pub(crate) fn list_choices(&self, picker: &ListPicker) -> Vec<PickerChoice<ListPick>> {
        let mut choices: Vec<PickerChoice<ListPick>> = self
            .lists
            .iter()
            .filter(|list| list.template && filter_matches(&picker.filter, &list.name))
            .map(|list| PickerChoice {
                label: list.name.clone(),
                detail: list.base.to_string(),
                pick: ListPick::List(list.id),
            })
            .collect();
        let linked = self
            .adventure_by_id(picker.adventure)
            .is_some_and(|adventure| self.packing_list(adventure).is_some());
        if linked {
            choices.push(PickerChoice::plain("No packing list", ListPick::Unlink));
        }
        choices
    }

    /// A key of the picker of the Packing list box. Enter asks the session to link a copy of the
    /// template, or to remove the link. Esc closes.
    pub(crate) fn list_picker_key(&mut self, key: &KeyEvent) -> Option<Command> {
        let Some(Overlay::ListPicker(picker)) = &self.overlay else {
            return None;
        };
        let mut picker = picker.clone();
        self.overlay = None;
        let choices = self.list_choices(&picker);
        match picker_key(&mut picker.filter, &mut picker.cursor, choices.len(), key) {
            PickerKey::Stay => self.overlay = Some(Overlay::ListPicker(picker)),
            PickerKey::Close => {}
            PickerKey::Take => {
                let choice = self.list_choices(&picker).into_iter().nth(picker.cursor)?;
                let list = match choice.pick {
                    ListPick::List(id) => Some(id),
                    ListPick::Unlink => None,
                };
                return Some(Command::SetList {
                    id: picker.adventure,
                    list,
                });
            }
        }
        None
    }

    /// The store keeps the packing list of `id`. The adventures load again, and the cursor
    /// stays.
    pub(crate) fn list_stored(&mut self, adventures: Vec<Adventure>, id: AdventureId) {
        self.reloaded(adventures);
        let name = self
            .adventure_by_id(id)
            .and_then(|adventure| self.packing_list(adventure))
            .map(|list| list.name.clone());
        self.status.text = name.map_or_else(
            || "no packing list".to_owned(),
            |name| format!("packing list: {name}"),
        );
    }

    /// Another tab changed the store, for example a list removal that cleared a packing list.
    /// `adventures` is the new state. The selection, the line under the cursor and the scroll
    /// of the details stay, so the map and the caches stay too. An adventure whose tracks
    /// changed, also through `glisr route import` in another terminal, loses its shapes.
    pub(crate) fn reloaded(&mut self, adventures: Vec<Adventure>) {
        let selected = self.selected().map(|adventure| adventure.id);
        let place = self.inner_place();
        let kept = (self.detail_box, self.in_box, self.detail_scroll);
        let changed: Vec<AdventureId> = self
            .adventures
            .iter()
            .filter(|old| {
                adventures
                    .iter()
                    .find(|new| new.id == old.id)
                    .is_none_or(|new| track_stamps(new) != track_stamps(old))
            })
            .map(|old| old.id)
            .collect();
        self.adventures = adventures;
        for id in changed {
            self.drop_shapes(id);
            if Some(id) == selected {
                self.map.reset();
            }
        }
        self.refresh_order();
        if let Some(id) = selected
            && self.show(id)
        {
            (self.detail_box, self.in_box, self.detail_scroll) = kept;
            self.restore_inner(&place);
        } else {
            // The selected adventure went away, so the cursor stands on another one.
            self.reset_details();
            self.follow_selection();
        }
    }

    /// The name of the copy of the Packing list box: the adventure name and its start date, as
    /// `Elbe Valley, 1.12.2026`, or the adventure name alone without a date.
    pub(crate) fn copy_name(adventure: &Adventure) -> String {
        adventure.start_date.map_or_else(
            || adventure.name.clone(),
            |date| {
                let (day, month, year) = (date.day(), date.month(), date.year());
                format!("{}, {day}.{month}.{year}", adventure.name)
            },
        )
    }

    /// `gp`: the packing list of the selected adventure opens in the Gear tab. Without a link
    /// to a list of the Gear tab, a message shows.
    pub(super) fn open_list(&mut self) -> Option<Command> {
        let adventure = self.selected()?;
        let Some(list) = self.packing_list(adventure).map(|list| list.id) else {
            "No packing list. The Packing list box links one.".clone_into(&mut self.status.text);
            return None;
        };
        Some(Command::OpenList(list))
    }

    /// `gw`: the start point of the selected adventure opens in the Weather tab. Without a
    /// track, a message shows.
    pub(super) fn open_weather(&mut self) -> Option<Command> {
        let adventure = self.selected()?;
        if start_place(adventure).is_none() {
            "No track, so no start point for the weather.".clone_into(&mut self.status.text);
            return None;
        }
        Some(Command::OpenWeather(adventure.id))
    }

    /// `gt`: the selected adventure opens in the Transport tab.
    pub(super) fn open_transport(&self) -> Option<Command> {
        self.selected()
            .map(|adventure| Command::OpenTransport(adventure.id))
    }

    /// The loop asks for the adventure `id`, for `gr` of the Gear tab. A filter that hides it
    /// clears, and the focus goes to the list.
    pub(crate) fn open_adventure(&mut self, id: AdventureId) {
        if self.adventure_by_id(id).is_none() {
            self.status.error = Some("The adventure is gone.".to_owned());
            return;
        }
        self.overlay = None;
        if !self.show(id) {
            self.set_filter("");
            self.show(id);
        }
        self.reset_details();
        self.focus_adventures();
    }
}

/// The kind and the `Stamp` of each track of `adventure`: a change of one means new shapes.
fn track_stamps(adventure: &Adventure) -> Vec<(crate::model::TrackKind, Stamp)> {
    adventure
        .tracks
        .iter()
        .map(|track| (track.kind, Stamp::of(track)))
        .collect()
}
