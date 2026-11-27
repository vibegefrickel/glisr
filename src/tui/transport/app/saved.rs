//! The keys on a saved transport: `x` with its question, `A` with the picker of the adventures
//! and the question of the direction, `od`, `gr` and `gp`, and the answers of the questions.

use crossterm::event::KeyEvent;
use tuilibr::text_field::TextField;

use crate::{
    model::{AdventureId, Attachment, Direction, Trip},
    transit::booking,
    tui::{
        frame::{Choice, QuestionView, question_answer},
        links::Navigate,
        picker::{PickerChoice, PickerKey, filter_matches, picker_key},
        transport::{
            app::{AdventurePicker, App, Ask, Command, Overlay, Pending, Question},
            format,
        },
    },
};

/// The title of the picker of `A`.
pub(crate) const ADVENTURE_PICKER_TITLE: &str = "Link to an adventure";

impl Question {
    /// The answers of each question. Esc cancels each.
    pub(crate) fn view(&self) -> QuestionView<'_> {
        let (answers, cancel): (&[(char, &str)], &str) = match self.ask {
            Ask::Remove(_) => (&[('y', "remove")], "keep"),
            Ask::Direction(..) => (&[('o', "outbound"), ('r', "return")], "cancel"),
            Ask::Replace(..) => (&[('y', "replace")], "cancel"),
        };
        QuestionView {
            text: &self.text,
            answers,
            cancel,
        }
    }
}

impl App {
    /// The selected transport, or a message that says how to select one.
    fn picked_trip(&mut self) -> Option<Trip> {
        let trip = self.selected_trip().cloned();
        if trip.is_none() {
            "Select a saved transport first: j k move the cursor".clone_into(&mut self.status.text);
        }
        trip
    }

    /// `x`: asks before it removes the selected transport.
    pub(super) fn remove_key(&mut self) {
        let Some(trip) = self.picked_trip() else {
            return;
        };
        self.overlay = Some(Overlay::Question(Question {
            text: format!("Remove the transport {}?", format::route(&trip, &self.zone)),
            ask: Ask::Remove(trip.id),
        }));
    }

    /// `A`: a linked transport loses its link. A transport without a link opens the picker of
    /// the adventures.
    pub(super) fn attach_key(&mut self) -> Option<Command> {
        let trip = self.picked_trip()?;
        if trip.attachment.is_some() {
            return Some(Command::Detach(trip.id));
        }
        if self.adventures.is_empty() {
            "No adventures yet. Add one in the Routes tab.".clone_into(&mut self.status.text);
            return None;
        }
        self.overlay = Some(Overlay::Adventures(AdventurePicker {
            trip: trip.id,
            filter: TextField::default(),
            cursor: 0,
        }));
        None
    }

    /// The open picker of `A`.
    pub(crate) const fn adventure_picker(&self) -> Option<&AdventurePicker> {
        match &self.overlay {
            Some(Overlay::Adventures(picker)) => Some(picker),
            _ => None,
        }
    }

    /// The adventures that the filter lets through, in the two groups of the Routes tab: the
    /// planned ones by the start date, then the done ones, the latest first.
    pub(crate) fn adventure_choices(
        &self,
        picker: &AdventurePicker,
    ) -> Vec<PickerChoice<AdventureId>> {
        let (mut planned, mut done): (Vec<_>, Vec<_>) = self
            .adventures
            .iter()
            .partition(|adventure| adventure.status == crate::model::Status::Planned);
        planned.sort_by_key(|adventure| (adventure.start_date.is_none(), adventure.start_date));
        done.sort_by_key(|adventure| std::cmp::Reverse(adventure.start_date));
        planned
            .into_iter()
            .chain(done)
            .map(|adventure| PickerChoice {
                label: adventure.name.clone(),
                detail: format::dates(adventure.start_date, adventure.end_date),
                pick: adventure.id,
            })
            .filter(|choice| filter_matches(&picker.filter, &choice.label))
            .collect()
    }

    /// A key while a picker is open: the picker of `A` or the picker of the hits of a place.
    pub(crate) fn pick_key(&mut self, key: &KeyEvent) -> Option<Command> {
        if self.adventure_picker().is_some() {
            self.adventure_picker_key(key)
        } else {
            self.place_picker_key(key)
        }
    }

    /// Enter in the picker of `A` asks for the direction.
    fn adventure_picker_key(&mut self, key: &KeyEvent) -> Option<Command> {
        let Some(Overlay::Adventures(mut picker)) = self.overlay.take() else {
            return None;
        };
        let choices = self.adventure_choices(&picker);
        let mut cursor = picker.cursor;
        match picker_key(&mut picker.filter, &mut cursor, choices.len(), key) {
            PickerKey::Close => {}
            PickerKey::Take => {
                let Some(choice) = choices.get(cursor) else {
                    self.overlay = Some(Overlay::Adventures(picker));
                    return None;
                };
                self.overlay = Some(Overlay::Question(Question {
                    text: format!("Link the transport to \"{}\" as:", choice.label),
                    ask: Ask::Direction(picker.trip, choice.pick),
                }));
            }
            PickerKey::Stay => {
                picker.cursor = cursor;
                self.overlay = Some(Overlay::Adventures(picker));
            }
        }
        None
    }

    /// A key while a question is open. The question takes every key.
    pub(crate) fn question_key(&mut self, key: &KeyEvent) -> Option<Command> {
        let Some(Overlay::Question(question)) = self.overlay.take() else {
            return None;
        };
        let answer = match question_answer(key, &question.view()) {
            Some(Choice::Picked(answer)) => answer,
            Some(Choice::Cancel) => return None,
            None => {
                self.overlay = Some(Overlay::Question(question));
                return None;
            }
        };
        match question.ask {
            Ask::Remove(id) => Some(Command::Remove(id)),
            Ask::Direction(trip, adventure) => {
                let direction = if answer == 1 {
                    Direction::Return
                } else {
                    Direction::Outbound
                };
                let attachment = Attachment {
                    adventure,
                    direction,
                };
                self.link_or_ask(Pending::Saved(trip), attachment)
            }
            Ask::Replace(pending, attachment) => Some(pending.command(attachment)),
        }
    }

    /// `od`: bahn.de with the result or the transport under the cursor. Without one, the
    /// search of bahn.de.
    pub(super) fn open_bahn(&self) -> Command {
        let itinerary = self
            .selected_result()
            .map(|found| &found.itinerary)
            .or_else(|| self.selected_trip().map(|trip| &trip.itinerary));
        Command::Open(itinerary.map_or_else(
            || booking::BAHN_SEARCH.to_owned(),
            |itinerary| booking::bahn_url(itinerary, &self.zone),
        ))
    }

    /// `gr`: the adventure of the selected transport in the Routes tab.
    pub(super) fn open_routes(&mut self) -> Option<Command> {
        let trip = self.picked_trip()?;
        let Some(adventure) = self.trip_adventure(&trip) else {
            "The transport has no adventure. A links one.".clone_into(&mut self.status.text);
            return None;
        };
        Some(Command::Navigate(Navigate::Routes(adventure.id)))
    }

    /// `gp`: the packing list of the adventure of the selected transport in the Gear tab.
    pub(super) fn open_list(&mut self) -> Option<Command> {
        let trip = self.picked_trip()?;
        let Some(adventure) = self.trip_adventure(&trip) else {
            "The transport has no adventure. A links one.".clone_into(&mut self.status.text);
            return None;
        };
        let Some(list) = self.packing_list(adventure).map(|list| list.id) else {
            "No packing list. p in Routes links one.".clone_into(&mut self.status.text);
            return None;
        };
        Some(Command::Navigate(Navigate::Gear(list)))
    }
}
