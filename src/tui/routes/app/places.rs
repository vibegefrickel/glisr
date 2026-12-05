//! `ob` without a track: the prompt takes coordinates or a place name. Coordinates open
//! brouter-web at once. A name goes to the place search of the Weather tab, which the session
//! runs in a task, and the hits open in the picker of `PLAN.md`.

use crossterm::event::KeyEvent;
use tuilibr::text_field::TextField;

use crate::{
    geo::{coordinates, search::Hit},
    model::Coordinate,
    tracks::brouter::{self, View},
    tui::{
        picker::{PickerChoice, PickerKey, filter_matches, picker_key},
        routes::app::{App, Command, Overlay},
    },
};

/// The title of the picker of the places.
pub(crate) const PLACE_PICKER_TITLE: &str = "brouter-web at";

/// The open picker with the hits of a place search.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PlacePicker {
    pub(crate) hits: Vec<Hit>,
    pub(crate) filter: TextField,
    /// The index of the selected choice.
    pub(crate) cursor: usize,
}

impl App {
    /// The command of the text of the prompt of `ob`: the URL for coordinates, else the search of
    /// the name. Two numbers with one comma are coordinates, so a value out of range is an error
    /// and not a search.
    pub(super) fn brouter_command(&self, text: &str) -> Result<Command, String> {
        if text.is_empty() {
            return Err("write a place name or the coordinates".to_owned());
        }
        match coordinates::of_text(text) {
            None => Ok(Command::SearchPlace(text.to_owned())),
            Some(at) => {
                let at = at.map_err(|error| format!("{error:#}"))?;
                Ok(Command::Open(self.brouter_url(at.latitude, at.longitude)))
            }
        }
    }

    /// The URL of brouter-web around one point, without waypoints.
    fn brouter_url(&self, latitude: f64, longitude: f64) -> String {
        let centre = Coordinate {
            latitude,
            longitude,
        };
        brouter::url(View::at(centre), &[], &self.brouter_profile)
    }

    /// The session starts the search of `query`. Only the answer to the last search counts.
    pub(crate) fn search_place(&mut self, query: String) {
        self.status.text = format!("searching \"{query}\" …");
        self.place_search = Some(query);
    }

    /// The answer of the place search. The hits open in the picker. An answer of an older search
    /// changes nothing and gives `false`. A dialog that opened in the meantime keeps its place,
    /// so the hits drop with a note.
    pub(crate) fn places_found(&mut self, query: &str, result: Result<Vec<Hit>, String>) -> bool {
        if self.place_search.as_deref() != Some(query) {
            return false;
        }
        self.place_search = None;
        match result {
            Err(error) => self.status.error = Some(format!("The place search failed: {error}")),
            Ok(hits) if hits.is_empty() => {
                self.status.text = format!("No place matches \"{query}\".");
            }
            Ok(_) if self.overlay.is_some() => {
                "The place search ended behind a dialog. ob searches again."
                    .clone_into(&mut self.status.text);
            }
            Ok(hits) => {
                // A prefix of before the answer cannot wait behind the picker.
                self.keys.reset();
                self.status.text.clear();
                self.overlay = Some(Overlay::PlacePicker(PlacePicker {
                    hits,
                    filter: TextField::default(),
                    cursor: 0,
                }));
            }
        }
        true
    }

    /// The open picker of the places.
    pub(crate) const fn place_picker(&self) -> Option<&PlacePicker> {
        match &self.overlay {
            Some(Overlay::PlacePicker(picker)) => Some(picker),
            _ => None,
        }
    }

    /// The hits whose name, region, country or coordinates contain the filter.
    pub(crate) fn place_choices(picker: &PlacePicker) -> Vec<PickerChoice<usize>> {
        picker
            .hits
            .iter()
            .enumerate()
            .filter(|(_, hit)| filter_matches(&picker.filter, &hit.label()))
            .map(|(index, hit)| PickerChoice {
                label: hit.description(),
                detail: hit.coordinates(),
                pick: index,
            })
            .collect()
    }

    /// A key of the picker of the places. Enter opens brouter-web at the place, Esc closes.
    pub(crate) fn place_picker_key(&mut self, key: &KeyEvent) -> Option<Command> {
        let Some(Overlay::PlacePicker(mut picker)) = self.overlay.take() else {
            return None;
        };
        let count = Self::place_choices(&picker).len();
        match picker_key(&mut picker.filter, &mut picker.cursor, count, key) {
            PickerKey::Stay => self.overlay = Some(Overlay::PlacePicker(picker)),
            PickerKey::Close => {}
            PickerKey::Take => {
                let choice = Self::place_choices(&picker)
                    .into_iter()
                    .nth(picker.cursor)?;
                let hit = picker.hits.get(choice.pick)?;
                return Some(Command::Open(self.brouter_url(hit.latitude, hit.longitude)));
            }
        }
        None
    }
}
