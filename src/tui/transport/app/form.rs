//! The search at the top of the list: the start, which is home or the track end of `gt`, and one
//! line with the destination and a spoken time, as `Bern tomorrow around 11`. The keys of the
//! line while `s` gives it the focus, the completion of the places of the Weather tab, and the
//! read of the start and of the destination.

use crossterm::event::{KeyCode, KeyEvent};
use jiff::ToSpan;
use tuilibr::{
    text_field::{TextField, line_edit_for_key},
    time::Spoken,
};

use crate::{
    geo::coordinates,
    model::{Attachment, Coordinate, Direction, Place},
    tui::transport::{
        app::{App, Command, Overlay},
        when::{self, Moment},
    },
};

/// The error of a search without home.
const NO_HOME: &str = "star a place in the Weather tab: home is the start of a search";

/// The place of the search that a place search or a stop search fills.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Field {
    /// The start: the track end of a return trip.
    From,
    /// The destination: the words of the line without the time.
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

/// The search that `gt` filled: a save of its result links the transport to the adventure. The
/// place of the track must keep its name. The place of home can change.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Target {
    pub(crate) attachment: Attachment,
    pub(crate) track: String,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct SearchForm {
    /// The start of a return trip of `gt`: the track end. `None`: home.
    pub(crate) start: Option<KnownPlace>,
    /// The destination and an optional spoken time.
    pub(crate) line: TextField,
    /// The point of the destination, while the words of the line keep its name.
    pub(crate) known: Option<KnownPlace>,
    pub(crate) target: Option<Target>,
}

impl App {
    /// `s` and Enter on the search: the line takes the keys.
    pub(super) fn focus_search(&mut self) {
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
    /// drops a stop lookup and keeps the line, `→` at the end of the line takes the completion,
    /// `↑` and `↓` move the day, and Backspace in an empty line puts the start back on home.
    pub(crate) fn search_key(&mut self, key: &KeyEvent) -> Option<Command> {
        match key.code {
            KeyCode::Esc => {
                self.overlay = None;
                self.lookup.take_if(|lookup| lookup.stops);
            }
            KeyCode::Enter => {
                self.overlay = None;
                let command = self.run_search();
                if command.is_none() && self.status.error.is_some() {
                    self.overlay = Some(Overlay::Search);
                }
                return command;
            }
            KeyCode::Right if self.take_completion() => {}
            KeyCode::Up => self.move_day(1),
            KeyCode::Down => self.move_day(-1),
            KeyCode::Backspace if self.form.line.text().is_empty() => self.form.start = None,
            _ => {
                if let Some(edit) = line_edit_for_key(key) {
                    self.form.line.edit_text(edit);
                }
            }
        }
        None
    }

    /// `↑` and `↓`: the same time on the day after or before. A line without a date moves from
    /// the day that it means. The line gets the text of the parser.
    fn move_day(&mut self, days: i64) {
        let today = self.today();
        let moved = Spoken::parse(self.form.line.text(), today).and_then(|spoken| {
            let date = when::day(&spoken, (self.clock)(), &self.zone)?
                .checked_add(days.days())
                .map_err(|error| format!("{error}"))?;
            Ok(Spoken {
                date: Some(date),
                ..spoken
            })
        });
        match moved {
            Ok(spoken) => self.form.line = spoken.text(today).as_str().into(),
            Err(error) => self.status.error = Some(error),
        }
    }

    /// The read of the line: the destination with the time words, and the moment of the search.
    pub(crate) fn read_line(&self) -> Result<(Spoken, Moment), String> {
        when::read(self.form.line.text(), (self.clock)(), &self.zone)
    }

    /// The text of the dim row under the line: the read moment, or the error of the parser.
    pub(crate) fn reading(&self) -> Result<String, String> {
        let (spoken, moment) = self.read_line()?;
        Ok(when::describe(&spoken, moment, (self.clock)(), &self.zone))
    }

    /// The start of the search: the track end of a return trip, else home.
    pub(crate) fn start(&self) -> Result<KnownPlace, String> {
        self.form
            .start
            .clone()
            .or_else(|| self.home_place())
            .ok_or_else(|| NO_HOME.to_owned())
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

    /// The link of a save, while the place of the track keeps the name of `gt`.
    pub(crate) fn attachment(&self) -> Option<Attachment> {
        let target = self.form.target.as_ref()?;
        let track = match target.attachment.direction {
            Direction::Outbound => self.read_line().ok()?.0.rest,
            Direction::Return => self.form.start.as_ref()?.text.clone(),
        };
        same_words(&track, &target.track).then_some(target.attachment)
    }

    /// The rest of the name of the first place of the Weather tab that starts with the line, the
    /// starred places first. An empty line, a full name and a line with a time complete nothing.
    pub(crate) fn completion(&self) -> Option<String> {
        let typed = self.form.line.text();
        let spoken = Spoken::parse(typed, self.today()).ok()?;
        if typed.is_empty() || spoken.date.is_some() || spoken.time.is_some() {
            return None;
        }
        let wanted = typed.to_lowercase();
        self.places_by_star()
            .map(Place::short_name)
            .find(|name| name.to_lowercase().starts_with(&wanted) && name.len() > typed.len())
            .and_then(|name| name.get(typed.len()..).map(str::to_owned))
    }

    /// `→` at the end of the line with a completion takes the whole name.
    fn take_completion(&mut self) -> bool {
        let Some(rest) = self.completion() else {
            return false;
        };
        let line = &mut self.form.line;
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

    /// The point of the destination `rest`: the known point, `lat, lon`, or a place of the
    /// Weather tab with this name, the starred places first. `Ok(None)` asks the place search of
    /// Open-Meteo. An empty destination is an error.
    pub(crate) fn destination_point(&self, rest: &str) -> Result<Option<Coordinate>, String> {
        if rest.is_empty() {
            return Err(
                "type the destination: a place of Weather, a place name or lat, lon, then a time \
                 as tomorrow around 11"
                    .to_owned(),
            );
        }
        if let Some(known) = self
            .form
            .known
            .as_ref()
            .filter(|known| same_words(&known.text, rest))
        {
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
