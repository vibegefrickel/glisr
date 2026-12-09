//! Enter in the search: the read of the start, the destination and the time, a place name
//! through the geocoder of Transitous, the picker of several hits, and the request to
//! Transitous.

use crossterm::event::KeyEvent;
use tuilibr::{text_field::TextField, time::Spoken};

use crate::{
    geo::search::Hit,
    model::Coordinate,
    transit::{Query, Search},
    tui::{
        picker::{PickerChoice, PickerKey, filter_matches, picker_key},
        transport::{
            app::{
                App, Command, Field, KnownPlace, Lookup, Overlay, PlacePicker, form::same_words,
            },
            when,
        },
    },
};

/// The error of a search before today.
const PAST: &str =
    "Transitous has no connections for a day before today: pick today or a later day";

/// The title of the picker of the hits.
pub(crate) const PLACE_PICKER_TITLE: &str = "Stations and places of Transitous";
/// The title of the picker of the stops near a track end.
pub(crate) const STOP_PICKER_TITLE: &str = "Stops of Transitous";

impl App {
    /// Reads the search and asks for the next step: the place search of the destination, or the
    /// search of Transitous. An error shows in the message row and in the dim row.
    pub(crate) fn run_search(&mut self) -> Option<Command> {
        if self.searching.is_some() || self.lookup.is_some() {
            self.status.error = Some("a search runs: wait for its results".to_owned());
            return None;
        }
        let read = self.read_line().and_then(|read| Ok((read, self.start()?)));
        let ((spoken, moment, back), start) = match read {
            Ok((read, Some(start))) => (read, start),
            Ok((_, None)) => {
                let query = self.start_name().unwrap_or_default();
                self.lookup = Some(Lookup {
                    field: Field::From,
                    query: query.clone(),
                    stops: false,
                });
                return Some(Command::FindPlace(query));
            }
            Err(error) => return self.search_error(error),
        };
        // Transitous answers a day before today with HTTP status 400.
        let past = |moment: &when::Moment| {
            moment.time.to_zoned_datetime(self.zone.clone()).date() < self.today()
        };
        if past(&moment) || back.as_ref().is_some_and(|(_, moment)| past(moment)) {
            return self.search_error(PAST.to_owned());
        }
        let to = match self.destination_point(&spoken.rest) {
            Ok(Some(point)) => point,
            Ok(None) => {
                self.lookup = Some(Lookup {
                    field: Field::To,
                    query: spoken.rest.clone(),
                    stops: false,
                });
                return Some(Command::FindPlace(spoken.rest));
            }
            Err(error) => return self.search_error(error),
        };
        // The message row says that the search goes there and back.
        if back.is_some()
            && let Ok(reading) = self.reading()
        {
            self.status.text = reading;
        }
        Some(Command::Search(Box::new(Search {
            query: Query {
                from: start.point,
                to,
                time: moment.time,
                arrive_by: moment.arrive_by,
            },
            origin: start.text,
            destination: spoken.rest,
            way: self.way(),
            back: back.map(|(back, _)| back),
        })))
    }

    /// Shows `error` and gives no command.
    fn search_error(&mut self, error: String) -> Option<Command> {
        self.status.error = Some(error);
        None
    }

    /// The end of the place search of `query`. No hit is an error, one hit fills its place and
    /// the search goes on, and several hits open the picker. An answer of another name changes
    /// nothing.
    pub(crate) fn places_found(
        &mut self,
        query: &str,
        result: Result<Vec<Hit>, String>,
    ) -> Option<Command> {
        let lookup = self.lookup.take_if(|lookup| lookup.query == query)?;
        if lookup.stops {
            return self.stops_found(lookup.field, result);
        }
        match result {
            Err(error) => self.lookup_error(format!("the place search failed: {error}")),
            Ok(hits) if hits.is_empty() => self.lookup_error(format!(
                "no place or station \"{query}\": type a station, a place of Weather or lat, lon"
            )),
            Ok(mut hits) if hits.len() == 1 => {
                let hit = hits.remove(0);
                self.take_hit(lookup.field, &hit)
            }
            Ok(hits) => {
                self.ready = Some(PlacePicker {
                    field: lookup.field,
                    stops: false,
                    hits,
                    filter: TextField::default(),
                    cursor: 0,
                });
                self.open_ready();
                None
            }
        }
    }

    /// Asks for the stops near the track end `at` of `field`. Until the answer comes, and
    /// without a stop, the place keeps the point of the track.
    pub(super) fn find_stops(&mut self, field: Field, at: Coordinate) -> Command {
        let query = format!("{},{}", at.latitude, at.longitude);
        self.lookup = Some(Lookup {
            field,
            query: query.clone(),
            stops: true,
        });
        Command::FindStops { query, at }
    }

    /// The end of the stop search of a track end. One stop fills the place, and several open
    /// the picker, the nearest first. An error or no stop keeps the point of the track.
    fn stops_found(&mut self, field: Field, result: Result<Vec<Hit>, String>) -> Option<Command> {
        match result {
            Err(error) => {
                self.status.error = Some(format!(
                    "the stop search failed: {error}. The search uses the point of the track."
                ));
            }
            Ok(hits) if hits.is_empty() => {
                "No stop near the track: the search uses the point of the track."
                    .clone_into(&mut self.status.text);
            }
            Ok(mut hits) if hits.len() == 1 => {
                let hit = hits.remove(0);
                self.take_stop(field, &hit);
            }
            Ok(hits) => {
                self.ready = Some(PlacePicker {
                    field,
                    stops: true,
                    hits,
                    filter: TextField::default(),
                    cursor: 0,
                });
                if self.overlay == Some(Overlay::Search) {
                    self.overlay = None;
                }
                self.open_ready();
            }
        }
        None
    }

    /// The stop goes into the place of the track end, which stays the place of the link. The
    /// search takes the keys, so the day can change before Enter.
    fn take_stop(&mut self, field: Field, hit: &Hit) {
        // A stop name with a date shows its error, and the search waits for an edit.
        self.take_place(field, hit);
        if let Some(target) = &mut self.form.target {
            hit.name.clone_into(&mut target.track);
        }
        if self.overlay.is_none() {
            self.overlay = Some(Overlay::Search);
        }
    }

    /// An error of the place search: the search takes the keys again, unless another overlay
    /// is open.
    fn lookup_error(&mut self, error: String) -> Option<Command> {
        if self.overlay.is_none() {
            self.overlay = Some(Overlay::Search);
        }
        self.search_error(error)
    }

    /// Opens the picker of the waiting hits. While a question or the help is open, the hits
    /// wait.
    pub(crate) fn open_ready(&mut self) {
        if self.overlay.is_some() {
            return;
        }
        if let Some(picker) = self.ready.take() {
            // A prefix of before the answer cannot wait behind the picker.
            self.keys.reset();
            self.overlay = Some(Overlay::Places(picker));
        }
    }

    /// The hit goes into its place with its point, and the search goes on.
    fn take_hit(&mut self, field: Field, hit: &Hit) -> Option<Command> {
        if !self.take_place(field, hit) {
            if self.overlay.is_none() {
                self.overlay = Some(Overlay::Search);
            }
            return None;
        }
        self.run_search()
    }

    /// The hit with its point becomes the start or the destination, before the time words of
    /// its field. The field gets the text of the parser. A field that does not parse keeps only
    /// the name. `false`, with the error, when the name holds a date or a time, such as
    /// `Straße des 17. Juni`, so the field does not read back as the name.
    fn take_place(&mut self, field: Field, hit: &Hit) -> bool {
        let known = Some(KnownPlace {
            text: hit.name.clone(),
            point: Coordinate {
                latitude: hit.latitude,
                longitude: hit.longitude,
            },
        });
        let today = self.today();
        let spoken = when::parse(self.field_mut(field).text(), today).unwrap_or_default();
        let text = Spoken {
            rest: hit.name.clone(),
            ..spoken
        }
        .text(today);
        *self.field_mut(field) = text.as_str().into();
        match field {
            Field::From => self.form.start = known,
            Field::To => self.form.known = known,
        }
        let reads_back = self.reads_back(field, &hit.name);
        if !reads_back {
            self.status.error = Some(time_in_name(&hit.name));
        }
        reads_back
    }

    /// `true` when the text of `field` reads with `name` as its place, so no word of the name
    /// reads as a date or a time.
    pub(super) fn reads_back(&mut self, field: Field, name: &str) -> bool {
        let today = self.today();
        when::parse(self.field_mut(field).text(), today)
            .is_ok_and(|read| same_words(&read.rest, name))
    }

    /// The open picker of the hits.
    pub(crate) const fn place_picker(&self) -> Option<&PlacePicker> {
        match &self.overlay {
            Some(Overlay::Places(picker)) => Some(picker),
            _ => None,
        }
    }

    /// The hits that the filter lets through. Each picks the index into `hits`.
    pub(crate) fn place_choices(picker: &PlacePicker) -> Vec<PickerChoice<usize>> {
        picker
            .hits
            .iter()
            .enumerate()
            .map(|(index, hit)| PickerChoice {
                label: hit.description(),
                detail: hit.coordinates(),
                pick: index,
            })
            .filter(|choice| filter_matches(&picker.filter, &choice.label))
            .collect()
    }

    /// A key while the picker of the hits is open. Enter takes the hit, and Esc ends the
    /// search with the focus on the line.
    pub(crate) fn place_picker_key(&mut self, key: &KeyEvent) -> Option<Command> {
        let Some(Overlay::Places(mut picker)) = self.overlay.take() else {
            return None;
        };
        let choices = Self::place_choices(&picker);
        let mut cursor = picker.cursor;
        match picker_key(&mut picker.filter, &mut cursor, choices.len(), key) {
            PickerKey::Close => {
                self.overlay = Some(Overlay::Search);
                None
            }
            PickerKey::Take => {
                let Some(choice) = choices.get(cursor) else {
                    self.overlay = Some(Overlay::Places(picker));
                    return None;
                };
                let hit = picker.hits.swap_remove(choice.pick);
                if picker.stops {
                    self.take_stop(picker.field, &hit);
                    return None;
                }
                self.take_hit(picker.field, &hit)
            }
            PickerKey::Stay => {
                picker.cursor = cursor;
                self.overlay = Some(Overlay::Places(picker));
                None
            }
        }
    }
}

/// The error of a place name that holds a date or a time.
pub(super) fn time_in_name(name: &str) -> String {
    format!("the name \"{name}\" holds a date or a time: edit the line, then press Enter.")
}
