//! `f` with its prompts and the picker of the results, `x` with its question, and `od`.

use crossterm::event::{KeyCode, KeyEvent};
use jiff::civil::{Date, Time};
use tuilibr::text_field::{TextField, line_edit_for_key};

use crate::{
    geo::coordinates,
    model::{Adventure, Coordinate, Direction, Place, TripDraft},
    transit::{Found, Query, Search, booking},
    tui::{
        frame::{Choice, QuestionView, question_answer},
        picker::{PickerChoice, PickerKey, filter_matches, picker_key},
        transport::{
            app::{App, Command, Overlay, Prompt, PromptKind, Question, TripPicker},
            format,
            when::{self, When},
        },
    },
};

/// The title of the picker of the results.
pub(super) const TRIP_PICKER_TITLE: &str = "Trips of Transitous";

impl Question {
    /// `y` removes the trip, and Esc keeps it.
    pub(crate) fn view(&self) -> QuestionView<'_> {
        QuestionView {
            text: &self.text,
            answers: &[('y', "remove")],
            cancel: "keep",
        }
    }
}

impl App {
    /// `f`: the prompt of the time. The adventure needs a track and the date of the direction
    /// first, so the prompt never asks in vain. The prompt starts with the departure of the
    /// stored trip.
    pub(super) fn search_key(&mut self) -> Option<Command> {
        if self.searching.is_some() {
            self.status.error = Some("a search runs: wait for its results".to_owned());
            return None;
        }
        let adventure = self.selected()?;
        let direction = self.direction;
        if let Err(error) = Self::search_target(adventure, direction) {
            self.status.error = Some(error);
            return None;
        }
        let when = self.trip(adventure.id, direction).map_or_else(
            || When {
                arrive_by: false,
                time: match direction {
                    Direction::Outbound => Time::constant(7, 0, 0, 0),
                    Direction::Return => Time::constant(15, 0, 0, 0),
                },
            },
            |trip| When {
                arrive_by: false,
                time: trip
                    .itinerary
                    .departure
                    .to_zoned_datetime(self.zone.clone())
                    .time(),
            },
        );
        self.overlay = Some(Overlay::Prompt(Prompt {
            kind: PromptKind::Time(direction),
            field: TextField::from(when.text().as_str()),
        }));
        None
    }

    /// The point of the track and the date of the search. An error names what is missing.
    fn search_target(
        adventure: &Adventure,
        direction: Direction,
    ) -> Result<(Coordinate, Date), String> {
        let point = Self::track_point(adventure, direction)
            .ok_or("the adventure has no track: import one with i in the Routes tab")?;
        let date = match direction {
            Direction::Outbound => adventure.start_date,
            Direction::Return => adventure.end_date,
        }
        .ok_or("the adventure has no dates: set them with d in the Routes tab")?;
        Ok((point, date))
    }

    /// A key while a prompt or a question is open. The dialog takes every key.
    pub(crate) fn dialog_key(&mut self, key: &KeyEvent) -> Option<Command> {
        match self.overlay.take()? {
            Overlay::Prompt(prompt) => self.prompt_key(prompt, key),
            Overlay::Question(question) => match question_answer(key, &question.view()) {
                Some(Choice::Picked(_)) => {
                    Some(Command::Remove(question.adventure, question.direction))
                }
                Some(Choice::Cancel) => None,
                None => {
                    self.overlay = Some(Overlay::Question(question));
                    None
                }
            },
            overlay => {
                self.overlay = Some(overlay);
                None
            }
        }
    }

    /// Enter takes the text, Esc closes the prompt, and the other keys edit the text. A bad text
    /// closes the prompt with an error. Esc ends the flow of a pending adventure.
    fn prompt_key(&mut self, mut prompt: Prompt, key: &KeyEvent) -> Option<Command> {
        match key.code {
            KeyCode::Esc => {
                self.release_pending();
                None
            }
            KeyCode::Enter => match self.prompt_enter(&prompt.kind, prompt.field.text()) {
                Ok(command) => command,
                Err(error) => {
                    self.status.error = Some(error);
                    None
                }
            },
            _ => {
                if let Some(edit) = line_edit_for_key(key) {
                    prompt.field.edit_text(edit);
                }
                self.overlay = Some(Overlay::Prompt(prompt));
                None
            }
        }
    }

    /// The time starts the search when home is known, else it asks for home.
    fn prompt_enter(&mut self, kind: &PromptKind, text: &str) -> Result<Option<Command>, String> {
        match *kind {
            PromptKind::Time(direction) => {
                let when = when::parse(text)?;
                if let Some(home) = self.home().cloned() {
                    return self.search(direction, when, &home).map(Some);
                }
                self.overlay = Some(Overlay::Prompt(Prompt {
                    kind: PromptKind::Home(direction, when),
                    field: TextField::default(),
                }));
                Ok(None)
            }
            PromptKind::Home(direction, when) => {
                let home = self.home_place(text)?;
                self.search(direction, when, &home).map(Some)
            }
        }
    }

    /// Coordinates, or the name of a place of the Weather tab.
    fn home_place(&self, text: &str) -> Result<Place, String> {
        let text = text.trim();
        if let Some(read) = coordinates::of_text(text) {
            let at = read.map_err(|error| format!("{error:#}"))?;
            return Ok(Place::at(at.latitude, at.longitude));
        }
        let wanted = text.to_lowercase();
        self.places
            .iter()
            .find(|place| !wanted.is_empty() && place.title().to_lowercase().contains(&wanted))
            .cloned()
            .ok_or_else(|| {
                format!(
                    "no place \"{text}\" in the Weather tab: type lat, lon, or star a place with s in the Weather tab"
                )
            })
    }

    /// The search of the trip of `direction` between home and the track.
    fn search(&self, direction: Direction, when: When, home: &Place) -> Result<Command, String> {
        let adventure = self.selected().ok_or("no adventure")?;
        let (point, date) = Self::search_target(adventure, direction)?;
        let time = when.on(date, &self.zone)?;
        let home_point = Coordinate {
            latitude: home.latitude,
            longitude: home.longitude,
        };
        let track_name = adventure
            .region
            .clone()
            .filter(|region| !region.trim().is_empty())
            .unwrap_or_else(|| adventure.name.clone());
        let (from, to, origin, destination) = match direction {
            Direction::Outbound => (home_point, point, home.short_name(), track_name),
            Direction::Return => (point, home_point, track_name, home.short_name()),
        };
        Ok(Command::Search(Box::new(Search {
            adventure: adventure.id,
            direction,
            origin,
            destination,
            query: Query {
                from,
                to,
                time,
                arrive_by: when.arrive_by,
            },
        })))
    }

    /// The end of the search of the session. The picker opens on the adventure and the box of
    /// the search. An error or no result shows in the message row, and an adventure without
    /// transport and outside a flow leaves the list.
    pub(crate) fn found(&mut self, search: Search, result: Result<Vec<Found>, String>) {
        self.searching = None;
        match result {
            Err(error) => self.status.error = Some(format!("the search failed: {error}")),
            Ok(found) if found.is_empty() => {
                self.status.error = Some(
                    "Transitous found no trip: try another time or a later departure".to_owned(),
                );
            }
            Ok(found) => {
                self.ready = Some(TripPicker {
                    search,
                    found,
                    filter: TextField::default(),
                    cursor: 0,
                });
                self.open_ready();
            }
        }
        let selected = self.selected().map(|adventure| adventure.id);
        self.sync_list(selected);
    }

    /// Opens the picker of the waiting results on the adventure and the box of their search.
    /// While a question or the help is open, the results wait.
    pub(crate) fn open_ready(&mut self) {
        if self.overlay.is_some() {
            return;
        }
        let Some(picker) = self.ready.take() else {
            return;
        };
        self.select_adventure(picker.search.adventure);
        self.direction = picker.search.direction;
        self.overlay = Some(Overlay::Picker(picker));
    }

    /// The open picker of the results.
    pub(crate) const fn picker(&self) -> Option<&TripPicker> {
        match &self.overlay {
            Some(Overlay::Picker(picker)) => Some(picker),
            _ => None,
        }
    }

    /// The title of the picker: the direction and the adventure of its search, so a picker
    /// that opened while another tab showed says where Enter stores the trip.
    pub(crate) fn picker_title(&self, picker: &TripPicker) -> String {
        let name = self
            .adventures
            .iter()
            .find(|adventure| adventure.id == picker.search.adventure)
            .map_or("", |adventure| adventure.name.as_str());
        format!(
            "{TRIP_PICKER_TITLE} · {} · {name}",
            picker.search.direction.key()
        )
    }

    /// The choices that the filter of the picker lets through. Each picks the index into
    /// `found`.
    pub(crate) fn picker_choices(&self, picker: &TripPicker) -> Vec<PickerChoice<usize>> {
        let date = format::date(picker.search.query.time, &self.zone);
        picker
            .found
            .iter()
            .enumerate()
            .map(|(index, found)| PickerChoice {
                label: format::choice_label(&found.itinerary, date, &self.zone),
                detail: format::choice_detail(&found.itinerary),
                pick: index,
            })
            .filter(|choice| filter_matches(&picker.filter, &choice.label))
            .collect()
    }

    /// A key while the picker is open. Enter stores the itinerary under the cursor. Esc ends the
    /// flow of a pending adventure.
    pub(crate) fn picker_key(&mut self, key: &KeyEvent) -> Option<Command> {
        let Some(Overlay::Picker(mut picker)) = self.overlay.take() else {
            return None;
        };
        let choices = self.picker_choices(&picker);
        let mut cursor = picker.cursor;
        match picker_key(&mut picker.filter, &mut cursor, choices.len(), key) {
            PickerKey::Close => {
                self.release_pending();
                None
            }
            PickerKey::Take => {
                let Some(choice) = choices.get(cursor) else {
                    self.overlay = Some(Overlay::Picker(picker));
                    return None;
                };
                let found = picker.found.swap_remove(choice.pick);
                let search = picker.search;
                Some(Command::Save(
                    search.adventure,
                    Box::new(TripDraft {
                        direction: search.direction,
                        origin: search.origin,
                        destination: search.destination,
                        itinerary: found.itinerary,
                        json: found.json,
                    }),
                ))
            }
            PickerKey::Stay => {
                picker.cursor = cursor;
                self.overlay = Some(Overlay::Picker(picker));
                None
            }
        }
    }

    /// `x`: asks before it removes the trip of the box.
    pub(super) fn remove_key(&mut self) {
        let Some(adventure) = self.selected() else {
            return;
        };
        let direction = self.direction;
        if self.trip(adventure.id, direction).is_none() {
            self.status.error = Some(format!(
                "\"{}\" has no {} trip",
                adventure.name,
                direction.key()
            ));
            return;
        }
        self.overlay = Some(Overlay::Question(Question {
            text: format!(
                "Remove the {} trip of \"{}\"?",
                direction.key(),
                adventure.name
            ),
            adventure: adventure.id,
            direction,
        }));
    }

    /// `od`: bahn.de with the trip of the box. Without a trip, the search of bahn.de.
    pub(super) fn open_bahn(&self) -> Option<Command> {
        let adventure = self.selected()?;
        let url = self.trip(adventure.id, self.direction).map_or_else(
            || booking::BAHN_SEARCH.to_owned(),
            |trip| booking::bahn_url(&trip.itinerary, &self.zone),
        );
        Some(Command::Open(url))
    }
}
