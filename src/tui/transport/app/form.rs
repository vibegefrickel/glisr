//! The search at the top of the list: the fields `from`, `to` and `when`, their keys while `s`
//! gives them the focus, the completion of the places of the Weather tab, and the read of a
//! place field.

use crossterm::event::{KeyCode, KeyEvent};
use jiff::ToSpan;
use tuilibr::text_field::{TextField, line_edit_for_key};

use crate::{
    geo::coordinates,
    model::{Attachment, Coordinate, Direction, Place},
    tui::transport::{
        app::{App, Command, Overlay},
        when::{self, When},
    },
};

/// The field of the search with the focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Field {
    #[default]
    From,
    To,
    When,
}

impl Field {
    /// `Tab` goes to the next field, `BackTab` to the one before.
    const fn next(self, forward: bool) -> Self {
        match (self, forward) {
            (Self::From, true) | (Self::When, false) => Self::To,
            (Self::To, true) | (Self::From, false) => Self::When,
            (Self::When, true) | (Self::To, false) => Self::From,
        }
    }

    /// The label in front of the field.
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::From => "from ",
            Self::To => "to ",
            Self::When => "when ",
        }
    }
}

/// A place whose point is known for one text: the place of `gt` or a picked hit. A changed text
/// reads the field again.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct KnownPlace {
    pub(crate) text: String,
    pub(crate) point: Coordinate,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct PlaceField {
    pub(crate) field: TextField,
    pub(crate) known: Option<KnownPlace>,
}

impl PlaceField {
    /// A field with `text` at the known `point`.
    pub(crate) fn known(text: &str, point: Coordinate) -> Self {
        Self {
            field: TextField::from(text),
            known: Some(KnownPlace {
                text: text.to_owned(),
                point,
            }),
        }
    }

    /// The typed text without the spaces at the ends.
    pub(crate) fn text(&self) -> &str {
        self.field.text().trim()
    }

    /// The known point, while the text is still the text of that point.
    fn known_point(&self) -> Option<Coordinate> {
        self.known
            .as_ref()
            .filter(|known| known.text.trim() == self.text())
            .map(|known| known.point)
    }
}

/// The search that `gt` filled: a save of its result links the transport to the adventure. The
/// field of the track must keep its text. The field of home can change.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Target {
    pub(crate) attachment: Attachment,
    pub(crate) track: String,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct SearchForm {
    pub(crate) from: PlaceField,
    pub(crate) to: PlaceField,
    /// Empty: now.
    pub(crate) when: TextField,
    /// The field with the focus while the search takes the keys.
    pub(crate) field: Field,
    pub(crate) target: Option<Target>,
}

impl SearchForm {
    /// The place field `field`. `When` has none.
    pub(crate) const fn place(&self, field: Field) -> Option<&PlaceField> {
        match field {
            Field::From => Some(&self.from),
            Field::To => Some(&self.to),
            Field::When => None,
        }
    }

    pub(crate) const fn place_mut(&mut self, field: Field) -> Option<&mut PlaceField> {
        match field {
            Field::From => Some(&mut self.from),
            Field::To => Some(&mut self.to),
            Field::When => None,
        }
    }

    /// The link of a save, while the field of the track keeps the text of `gt`.
    pub(crate) fn attachment(&self) -> Option<Attachment> {
        let target = self.target.as_ref()?;
        let track = match target.attachment.direction {
            Direction::Outbound => &self.to,
            Direction::Return => &self.from,
        };
        (track.text() == target.track.trim()).then_some(target.attachment)
    }
}

impl App {
    /// `s` and Enter on the search: its fields take the keys, from the field `from` on.
    pub(super) fn focus_search(&mut self) {
        self.form.field = Field::From;
        self.edit_search();
    }

    /// The cursor goes to the search, and its fields take the keys.
    pub(super) fn edit_search(&mut self) {
        self.cursor = 0;
        self.scroll = 0;
        self.pane = crate::tui::transport::app::Pane::List;
        self.panes.show_list();
        self.overlay = Some(Overlay::Search);
    }

    /// A key while the search takes the keys. `Tab` changes the field, Enter runs the search,
    /// Esc leaves the search, drops a stop lookup and keeps the texts, `→` at the end of a
    /// place takes the completion, and `+` and `-` in `when` move the day.
    pub(crate) fn search_key(&mut self, key: &KeyEvent) -> Option<Command> {
        match key.code {
            KeyCode::Esc => {
                self.overlay = None;
                self.lookup.take_if(|lookup| lookup.stops);
            }
            KeyCode::Tab => self.form.field = self.form.field.next(true),
            KeyCode::BackTab => self.form.field = self.form.field.next(false),
            KeyCode::Enter => {
                self.overlay = None;
                let command = self.run_search();
                if command.is_none() && self.status.error.is_some() {
                    self.overlay = Some(Overlay::Search);
                }
                return command;
            }
            KeyCode::Right if self.take_completion() => {}
            KeyCode::Char(sign @ ('+' | '-')) if self.form.field == Field::When => {
                self.move_day(if sign == '+' { 1 } else { -1 });
            }
            _ => {
                if let Some(edit) = line_edit_for_key(key) {
                    self.focused_text_mut().edit_text(edit);
                }
            }
        }
        None
    }

    /// `+` and `-` in `when`: the same time on the day after or before. A time without a day
    /// moves from today.
    fn move_day(&mut self, days: i64) {
        let moved = when::parse(self.form.when.text()).and_then(|when| {
            let date = when.date.unwrap_or_else(|| self.today());
            let date = date
                .checked_add(days.days())
                .map_err(|error| format!("{error}"))?;
            Ok(When {
                date: Some(date),
                ..when
            })
        });
        match moved {
            Ok(when) => self.form.when = when.text().as_str().into(),
            Err(error) => self.status.error = Some(error),
        }
    }

    /// The text field with the focus.
    const fn focused_text_mut(&mut self) -> &mut TextField {
        match self.form.field {
            Field::From => &mut self.form.from.field,
            Field::To => &mut self.form.to.field,
            Field::When => &mut self.form.when,
        }
    }

    /// The rest of the name of the first place of the Weather tab that starts with the text of
    /// `field`, the starred places first. An empty text and a full name complete nothing.
    pub(crate) fn completion(&self, field: Field) -> Option<String> {
        let typed = self.form.place(field)?.field.text();
        if typed.is_empty() {
            return None;
        }
        let wanted = typed.to_lowercase();
        self.places_by_star()
            .map(Place::short_name)
            .find(|name| name.to_lowercase().starts_with(&wanted) && name.len() > typed.len())
            .and_then(|name| name.get(typed.len()..).map(str::to_owned))
    }

    /// `→` at the end of a place field with a completion takes the whole name.
    fn take_completion(&mut self) -> bool {
        let field = self.form.field;
        let Some(rest) = self.completion(field) else {
            return false;
        };
        let Some(place) = self.form.place_mut(field) else {
            return false;
        };
        if place.field.text_before_cursor().len() != place.field.text().len() {
            return false;
        }
        place.field.insert_text(&rest)
    }

    /// The places of the Weather tab, the starred places first.
    fn places_by_star(&self) -> impl Iterator<Item = &Place> {
        let starred = self.places.iter().filter(|place| place.starred);
        starred.chain(self.places.iter().filter(|place| !place.starred))
    }

    /// The point of a place field: the known point, `lat, lon`, or a place of the Weather tab
    /// with this name, the starred places first. `Ok(None)` asks the place search of
    /// Open-Meteo. An empty field is an error.
    pub(crate) fn place_point(&self, field: Field) -> Result<Option<Coordinate>, String> {
        let Some(place) = self.form.place(field) else {
            return Ok(None);
        };
        let text = place.text();
        if text.is_empty() {
            return Err(format!(
                "type the place of {}: a place of Weather, a place name or lat, lon",
                field.label().trim()
            ));
        }
        if let Some(point) = place.known_point() {
            return Ok(Some(point));
        }
        if let Some(read) = coordinates::of_text(text) {
            let at = read.map_err(|error| format!("{error:#}"))?;
            return Ok(Some(Coordinate {
                latitude: at.latitude,
                longitude: at.longitude,
            }));
        }
        let wanted = text.to_lowercase();
        Ok(self
            .places_by_star()
            .find(|place| {
                place.short_name().to_lowercase() == wanted
                    || place.title().to_lowercase() == wanted
            })
            .map(|place| Coordinate {
                latitude: place.latitude,
                longitude: place.longitude,
            }))
    }
}
