//! `a` with the picker of the adventures without transport, the flow of a new transport that `a`
//! and `gt` start, and the adventure that shows in the list while its flow runs.

use crossterm::event::KeyEvent;

use crate::{
    model::{AdventureId, Direction},
    tui::{
        picker::{PickerChoice, PickerKey, filter_matches, picker_key},
        transport::{
            app::{AdventurePicker, App, Command, Overlay, Pane},
            format,
        },
    },
};

/// The title of the picker of `a`.
pub(crate) const ADVENTURE_PICKER_TITLE: &str = "Adventures without transport";

impl App {
    /// `a`: the picker of the adventures without transport. Without such an adventure, a message
    /// shows.
    pub(super) fn add_key(&mut self) {
        if self.adventures.is_empty() {
            "No adventures yet. Add one in the Routes tab.".clone_into(&mut self.status.text);
            return;
        }
        if self
            .adventures
            .iter()
            .all(|adventure| self.has_transport(adventure.id))
        {
            "Every adventure has transport.".clone_into(&mut self.status.text);
            return;
        }
        self.overlay = Some(Overlay::Adventures(AdventurePicker::default()));
    }

    /// The open picker of `a`.
    pub(crate) const fn adventure_picker(&self) -> Option<&AdventurePicker> {
        match &self.overlay {
            Some(Overlay::Adventures(picker)) => Some(picker),
            _ => None,
        }
    }

    /// The adventures without transport that the filter lets through, in the two groups of the
    /// Routes tab. Each picks the id of its adventure.
    pub(crate) fn adventure_choices(
        &self,
        picker: &AdventurePicker,
    ) -> Vec<PickerChoice<AdventureId>> {
        let without = (0..self.adventures.len())
            .filter(|&index| !self.has_transport(self.adventures[index].id))
            .collect();
        let (planned, done) = self.grouped(without);
        planned
            .into_iter()
            .chain(done)
            .map(|index| {
                let adventure = &self.adventures[index];
                PickerChoice {
                    label: adventure.name.clone(),
                    detail: format::dates(adventure.start_date, adventure.end_date),
                    pick: adventure.id,
                }
            })
            .filter(|choice| filter_matches(&picker.filter, &choice.label))
            .collect()
    }

    /// A key while a picker is open: the picker of `a` or the picker of the results.
    pub(crate) fn pick_key(&mut self, key: &KeyEvent) -> Option<Command> {
        if self.adventure_picker().is_some() {
            self.adventure_picker_key(key)
        } else {
            self.picker_key(key)
        }
    }

    /// A key while the picker of `a` is open. Enter starts the flow for the adventure under the
    /// cursor.
    fn adventure_picker_key(&mut self, key: &KeyEvent) -> Option<Command> {
        let Some(Overlay::Adventures(mut picker)) = self.overlay.take() else {
            return None;
        };
        let choices = self.adventure_choices(&picker);
        let mut cursor = picker.cursor;
        match picker_key(&mut picker.filter, &mut cursor, choices.len(), key) {
            PickerKey::Close => None,
            PickerKey::Take => {
                let Some(choice) = choices.get(cursor) else {
                    self.overlay = Some(Overlay::Adventures(picker));
                    return None;
                };
                self.start_transport(choice.pick)
            }
            PickerKey::Stay => {
                picker.cursor = cursor;
                self.overlay = Some(Overlay::Adventures(picker));
                None
            }
        }
    }

    /// `a` and `gt`: the flow of a new transport for `id`, the same as `f` on the outbound box.
    /// The adventure shows in the list until the user leaves it or stores its first trip.
    pub(crate) fn start_transport(&mut self, id: AdventureId) -> Option<Command> {
        self.pending = Some(id);
        self.sync_list(Some(id));
        self.keep_cursor_visible();
        self.pane = Pane::Trips;
        self.direction = Direction::Outbound;
        self.search_key()
    }

    /// The list shows an adventure with transport. An adventure without transport shows while
    /// its flow runs: picked by `a` or `gt`, in a search, with waiting results or in the picker
    /// of the results.
    pub(crate) fn shows(&self, id: AdventureId) -> bool {
        self.has_transport(id)
            || self.pending == Some(id)
            || self
                .searching
                .as_ref()
                .is_some_and(|search| search.adventure == id)
            || self
                .ready
                .as_ref()
                .is_some_and(|picker| picker.search.adventure == id)
            || self.held_adventure() == Some(id)
    }

    /// Builds the list again and puts the cursor on `selected` if the list still shows it. A
    /// pending adventure with a trip has transport now and stays without the mark.
    pub(crate) fn sync_list(&mut self, selected: Option<AdventureId>) {
        if self.pending.is_some_and(|id| self.has_transport(id)) {
            self.pending = None;
        }
        self.refresh_order();
        if let Some(id) = selected {
            self.select_adventure(id);
        }
    }

    /// Esc, the cursor or a tab change left the flow: the pending adventure drops from the list.
    /// An empty list takes the focus, so its note does not show dimmed.
    pub(crate) fn release_pending(&mut self) {
        let selected = self.selected().map(|adventure| adventure.id);
        self.pending = None;
        self.sync_list(selected);
        if self.order.is_empty() {
            self.pane = Pane::Adventures;
        }
    }

    /// After a key or a click: a cursor on another adventure releases the pending one.
    pub(super) fn follow_cursor(&mut self) {
        let Some(id) = self.pending else {
            return;
        };
        if self.selected().is_none_or(|adventure| adventure.id != id) {
            self.release_pending();
        }
    }
}
