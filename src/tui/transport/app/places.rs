//! Enter in the search: the read of the two places and the time, a place name through the place
//! search of Open-Meteo, the picker of several hits, and the request to Transitous.

use crossterm::event::KeyEvent;
use tuilibr::text_field::TextField;

use crate::{
    geo::search::Hit,
    model::Coordinate,
    transit::{Query, Search},
    tui::{
        picker::{PickerChoice, PickerKey, filter_matches, picker_key},
        transport::{
            app::{App, Command, Field, Lookup, Overlay, PlaceField, PlacePicker},
            when,
        },
    },
};

/// The title of the picker of the hits.
pub(crate) const PLACE_PICKER_TITLE: &str = "Places of Open-Meteo";
/// The title of the picker of the stops near a track end.
pub(crate) const STOP_PICKER_TITLE: &str = "Stops of Transitous";

impl App {
    /// Reads the search and asks for the next step: the place search of a name, or the search
    /// of Transitous. An error shows in the message row and puts the focus on its field.
    pub(crate) fn run_search(&mut self) -> Option<Command> {
        if self.searching.is_some() || self.lookup.is_some() {
            self.status.error = Some("a search runs: wait for its results".to_owned());
            return None;
        }
        let time = match self.search_time() {
            Ok(time) => time,
            Err(error) => return self.field_error(Field::When, error),
        };
        let mut points = Vec::new();
        for field in [Field::From, Field::To] {
            match self.place_point(field) {
                Ok(Some(point)) => points.push(point),
                Ok(None) => {
                    let query = self.form.place(field)?.text().to_owned();
                    self.lookup = Some(Lookup {
                        field,
                        query: query.clone(),
                        stops: false,
                    });
                    return Some(Command::FindPlace(query));
                }
                Err(error) => return self.field_error(field, error),
            }
        }
        let (from, to) = (points[0], points[1]);
        Some(Command::Search(Box::new(self.search_of(from, to, time))))
    }

    /// The search of the form between two read places.
    fn search_of(&self, from: Coordinate, to: Coordinate, time: (jiff::Timestamp, bool)) -> Search {
        Search {
            origin: self.form.from.text().to_owned(),
            destination: self.form.to.text().to_owned(),
            query: Query {
                from,
                to,
                time: time.0,
                arrive_by: time.1,
            },
            attachment: self.form.attachment(),
        }
    }

    /// The moment of the field `when` and whether the trip arrives by it. An empty field
    /// departs now.
    fn search_time(&self) -> Result<(jiff::Timestamp, bool), String> {
        let text = self.form.when.text().trim();
        if text.is_empty() {
            return Ok(((self.clock)(), false));
        }
        let when = when::parse(text)?;
        Ok((when.on(self.today(), &self.zone)?, when.arrive_by))
    }

    /// Shows `error` and puts the focus of the search on `field`.
    fn field_error(&mut self, field: Field, error: String) -> Option<Command> {
        self.form.field = field;
        self.status.error = Some(error);
        None
    }

    /// The end of the place search of `query`. No hit is an error, one hit fills its field and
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
            Err(error) => {
                self.lookup_error(lookup.field, format!("the place search failed: {error}"))
            }
            Ok(hits) if hits.is_empty() => self.lookup_error(
                lookup.field,
                format!(
                    "no place \"{query}\": type a place of Weather, another place name or lat, lon"
                ),
            ),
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
    /// without a stop, the field keeps the point of the track.
    pub(super) fn find_stops(&mut self, field: Field, at: Coordinate) -> Command {
        let query = format!("{},{}", at.latitude, at.longitude);
        self.lookup = Some(Lookup {
            field,
            query: query.clone(),
            stops: true,
        });
        Command::FindStops { query, at }
    }

    /// The end of the stop search of a track end. One stop fills the field, and several open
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

    /// The stop goes into the field of the track end, which stays the field of the link. The
    /// search takes the keys on `when`, so the day can change before Enter.
    fn take_stop(&mut self, field: Field, hit: &Hit) {
        let point = Coordinate {
            latitude: hit.latitude,
            longitude: hit.longitude,
        };
        if let Some(place) = self.form.place_mut(field) {
            *place = PlaceField::known(&hit.name, point);
        }
        if let Some(target) = &mut self.form.target {
            hit.name.clone_into(&mut target.track);
        }
        self.form.field = Field::When;
        if self.overlay.is_none() {
            self.overlay = Some(Overlay::Search);
        }
    }

    /// An error of the place search: the search takes the keys again on `field`, unless
    /// another overlay is open.
    fn lookup_error(&mut self, field: Field, error: String) -> Option<Command> {
        if self.overlay.is_none() {
            self.overlay = Some(Overlay::Search);
        }
        self.field_error(field, error)
    }

    /// Opens the picker of the waiting hits. While a question or the help is open, the hits
    /// wait.
    pub(crate) fn open_ready(&mut self) {
        if self.overlay.is_some() {
            return;
        }
        if let Some(picker) = self.ready.take() {
            self.overlay = Some(Overlay::Places(picker));
        }
    }

    /// The hit goes into its field with its point, and the search goes on.
    fn take_hit(&mut self, field: Field, hit: &Hit) -> Option<Command> {
        let point = Coordinate {
            latitude: hit.latitude,
            longitude: hit.longitude,
        };
        *self.form.place_mut(field)? = PlaceField::known(&hit.name, point);
        self.run_search()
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
    /// search with the focus on the field.
    pub(crate) fn place_picker_key(&mut self, key: &KeyEvent) -> Option<Command> {
        let Some(Overlay::Places(mut picker)) = self.overlay.take() else {
            return None;
        };
        let choices = Self::place_choices(&picker);
        let mut cursor = picker.cursor;
        match picker_key(&mut picker.filter, &mut cursor, choices.len(), key) {
            PickerKey::Close => {
                self.form.field = picker.field;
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
