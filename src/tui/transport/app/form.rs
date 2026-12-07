//! The search at the top of the list: two fields, the start and one line with the destination
//! and a spoken time, as `Bern tomorrow around 11`. An empty start is home. `gt` fills both. The
//! keys of the fields while `s` gives the search the focus, the completion of the places of the
//! Weather tab, and the read of the start and of the destination.

use crossterm::event::{KeyCode, KeyEvent};
use jiff::ToSpan;
use tuilibr::{
    text_field::{TextField, line_edit_for_key},
    time::Spoken,
};

use crate::{
    geo::coordinates,
    model::{Coordinate, Place, Way},
    tui::transport::{
        app::{App, Command, Overlay},
        when::{self, Moment},
    },
};

/// The error of a search without home.
const NO_HOME: &str = "star a place in the Weather tab: home is the start of a search";

/// A field of the search: the field with the keys, or the place that a place search or a stop
/// search fills.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Field {
    /// The start. Empty, it is home.
    From,
    /// The destination: the words of the line without the time.
    #[default]
    To,
}

/// A place whose point is known for one name: home, the place of `gt` or a picked hit. A
/// destination with another name reads the line again.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct KnownPlace {
    pub(crate) text: String,
    pub(crate) point: Coordinate,
}

/// `true` when two names have the same words, so that the spaces of the parser do not count.
pub(super) fn same_words(first: &str, second: &str) -> bool {
    first.split_whitespace().eq(second.split_whitespace())
}

/// The search that `gt` or `R` filled. A save of the way there links the new transport to the
/// adventure while the place of the track keeps its name. The place of home can change. A way
/// back goes to its transport, whatever the fields say.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Target {
    pub(crate) way: Way,
    /// The name of the track place of a way there. Empty for a way back.
    pub(crate) track: String,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct SearchForm {
    /// The name of the start. Empty, the start is home.
    pub(crate) from: TextField,
    /// The point of the start, while the field keeps its name.
    pub(crate) start: Option<KnownPlace>,
    /// The destination and an optional spoken time.
    pub(crate) line: TextField,
    /// The point of the destination, while the words of the line keep its name.
    pub(crate) known: Option<KnownPlace>,
    pub(crate) target: Option<Target>,
    /// The field that takes the keys while the search has the focus.
    pub(crate) focus: Field,
}

impl App {
    /// `s` and Enter on the search: the line takes the keys.
    pub(super) fn focus_search(&mut self) {
        self.form.focus = Field::To;
        self.edit_search();
    }

    /// The cursor goes to the search, and its line takes the keys.
    pub(super) fn edit_search(&mut self) {
        self.cursor = 0;
        self.scroll = 0;
        self.pane = crate::tui::transport::app::Pane::List;
        self.panes.show_list();
        self.overlay = Some(Overlay::Search);
    }

    /// A key while the search takes the keys. Enter runs the search, Esc leaves the search,
    /// drops a stop lookup and keeps the fields, Tab and Shift+Tab change the field, `→` at the
    /// end of a field takes the completion, and `↑` and `↓` move the day.
    pub(crate) fn search_key(&mut self, key: &KeyEvent) -> Option<Command> {
        match key.code {
            KeyCode::Esc => {
                self.overlay = None;
                self.lookup.take_if(|lookup| lookup.stops);
            }
            KeyCode::Enter => return self.enter_search(),
            KeyCode::Tab | KeyCode::BackTab => {
                self.form.focus = match self.form.focus {
                    Field::From => Field::To,
                    Field::To => Field::From,
                };
            }
            KeyCode::Right if self.take_completion() => {}
            KeyCode::Up => self.move_day(1),
            KeyCode::Down => self.move_day(-1),
            _ => {
                if let Some(edit) = line_edit_for_key(key) {
                    self.focused_field().edit_text(edit);
                }
            }
        }
        None
    }

    /// Enter in the search: the search gives the keys back and runs. An error gives the keys to
    /// the search again.
    pub(super) fn enter_search(&mut self) -> Option<Command> {
        self.overlay = None;
        let command = self.run_search();
        if command.is_none() && self.status.error.is_some() {
            self.overlay = Some(Overlay::Search);
        }
        command
    }

    /// `↑` and `↓`: the same time on the day after or before. The fields get the text of the
    /// parser.
    fn move_day(&mut self, days: i64) {
        match self.moved_days(days) {
            Ok(moved) => {
                for (field, text) in moved {
                    *self.field_mut(field) = text.as_str().into();
                }
            }
            Err(error) => self.status.error = Some(error),
        }
    }

    /// The new texts of the fields that `↑` and `↓` move by `days`, from the days of the read of
    /// both fields, so that the search keeps its meaning. A search there and back moves both
    /// ways. Else the field with the date moves, then the field with the time, else the line.
    fn moved_days(&self, days: i64) -> Result<Vec<(Field, String)>, String> {
        let (now, today) = ((self.clock)(), self.today());
        let (there, _, back) = self.read_line()?;
        let start = when::parse(self.form.from.text(), today)?;
        let line = when::parse(self.form.line.text(), today)?;
        let there_day = when::day(&there, now, &self.zone)?;
        let moves = match back {
            Some((back, _)) => vec![
                (Field::From, start, there_day),
                (Field::To, line, when::day(&back, now, &self.zone)?),
            ],
            None if start.date.is_some() || (line.date.is_none() && start.time.is_some()) => {
                vec![(Field::From, start, there_day)]
            }
            None => vec![(Field::To, line, there_day)],
        };
        moves
            .into_iter()
            .map(|(field, spoken, day)| {
                let date = day
                    .checked_add(days.days())
                    .map_err(|error| format!("{error}"))?;
                let moved = Spoken {
                    date: Some(date),
                    ..spoken
                };
                Ok((field, moved.text(today)))
            })
            .collect()
    }

    /// The read of both fields: the destination with the time words of the way there, the
    /// moment of the search, and the way back of a search there and back.
    pub(crate) fn read_line(&self) -> Result<(Spoken, Moment, Option<when::Back>), String> {
        let (start, line) = (self.form.from.text(), self.form.line.text());
        when::read(start, line, (self.clock)(), &self.zone)
    }

    /// The name of the start without its time words. Empty, the start is home.
    pub(crate) fn start_name(&self) -> Result<String, String> {
        when::parse(self.form.from.text(), self.today()).map(|start| start.rest)
    }

    /// The text of the dim row under the line: the read moment, or the moments of the way
    /// there and of the way back, or the error of the parser.
    pub(crate) fn reading(&self) -> Result<String, String> {
        let (spoken, moment, back) = self.read_line()?;
        let describe = |spoken, moment| when::describe(spoken, moment, (self.clock)(), &self.zone);
        let there = describe(&spoken, moment);
        Ok(match back {
            Some((back, moment)) => format!("there: {there} · back: {}", describe(&back, moment)),
            None => there,
        })
    }

    /// The field with the keys.
    const fn focused_field(&mut self) -> &mut TextField {
        self.field_mut(self.form.focus)
    }

    /// The text field of `field`.
    pub(super) const fn field_mut(&mut self, field: Field) -> &mut TextField {
        match field {
            Field::From => &mut self.form.from,
            Field::To => &mut self.form.line,
        }
    }

    /// The start of the search: home for a field without a name, else the place of its name. `Ok(None)`
    /// asks the geocoder of Transitous.
    pub(crate) fn start(&self) -> Result<Option<KnownPlace>, String> {
        let name = self.start_name()?;
        let text = name.as_str();
        if text.is_empty() {
            return self
                .home_place()
                .map(Some)
                .ok_or_else(|| NO_HOME.to_owned());
        }
        let point = self.point_of(text, self.form.start.as_ref())?;
        Ok(point.map(|point| KnownPlace {
            text: text.to_owned(),
            point,
        }))
    }

    /// Home with its point, the first starred place of the Weather tab.
    pub(super) fn home_place(&self) -> Option<KnownPlace> {
        self.home().map(|home| KnownPlace {
            text: home.short_name(),
            point: Coordinate {
                latitude: home.latitude,
                longitude: home.longitude,
            },
        })
    }

    /// The way of a save. The way there of `gt` needs the name of the track place.
    pub(crate) fn way(&self) -> Option<Way> {
        let target = self.form.target.as_ref()?;
        match target.way {
            Way::Back(_) => Some(target.way),
            Way::There(_) => {
                same_words(&self.read_line().ok()?.0.rest, &target.track).then_some(target.way)
            }
        }
    }

    /// The rest of the name of the first place of the Weather tab that starts with the field
    /// with the keys, the starred places first. An empty field, a full name and a line with a
    /// time complete nothing.
    pub(crate) fn completion(&self) -> Option<String> {
        let typed = match self.form.focus {
            Field::From => self.form.from.text(),
            Field::To => self.form.line.text(),
        };
        let spoken = when::parse(typed, self.today()).ok()?;
        if typed.is_empty() || spoken.date.is_some() || spoken.time.is_some() {
            return None;
        }
        let wanted = typed.to_lowercase();
        self.places_by_star()
            .map(Place::short_name)
            .find(|name| name.to_lowercase().starts_with(&wanted) && name.len() > typed.len())
            .and_then(|name| name.get(typed.len()..).map(str::to_owned))
    }

    /// `→` at the end of the field with a completion takes the whole name.
    fn take_completion(&mut self) -> bool {
        let Some(rest) = self.completion() else {
            return false;
        };
        let line = self.focused_field();
        if line.text_before_cursor().len() != line.text().len() {
            return false;
        }
        line.insert_text(&rest)
    }

    /// The places of the Weather tab, the starred places first.
    fn places_by_star(&self) -> impl Iterator<Item = &Place> {
        let starred = self.places.iter().filter(|place| place.starred);
        starred.chain(self.places.iter().filter(|place| !place.starred))
    }

    /// The point of the destination `rest`. `Ok(None)` asks the geocoder of Transitous. An
    /// empty destination is an error.
    pub(crate) fn destination_point(&self, rest: &str) -> Result<Option<Coordinate>, String> {
        if rest.is_empty() {
            return Err(
                "type the destination: a station, a place of Weather or lat, lon, then a time \
                 as tomorrow around 11"
                    .to_owned(),
            );
        }
        self.point_of(rest, self.form.known.as_ref())
    }

    /// The point of the place `rest`: the point of `known` with the same name, `lat, lon`, or a
    /// place of the Weather tab with this name, the starred places first. `Ok(None)` asks the
    /// geocoder of Transitous.
    fn point_of(
        &self,
        rest: &str,
        known: Option<&KnownPlace>,
    ) -> Result<Option<Coordinate>, String> {
        if let Some(known) = known.filter(|known| same_words(&known.text, rest)) {
            return Ok(Some(known.point));
        }
        if let Some(read) = coordinates::of_text(rest) {
            let at = read.map_err(|error| format!("{error:#}"))?;
            return Ok(Some(Coordinate {
                latitude: at.latitude,
                longitude: at.longitude,
            }));
        }
        let wanted = rest.to_lowercase();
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
