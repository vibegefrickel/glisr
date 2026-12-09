//! The results of a search in the right pane: the end of the search, the cursor over the
//! itineraries, and `a`, which saves one as a transport.

use tuilibr::time::Spoken;

use crate::{
    model::{Neighbours, TransportId, TripDraft, Way},
    transit::{Found, Plan, Search},
    tui::transport::{
        app::{App, Ask, Command, Overlay, Pane, Question, Results},
        format,
    },
};

impl App {
    /// The end of the search of the session. The results show at the search, and the right
    /// pane takes the focus when no overlay is open. An error or no result shows in the message
    /// row.
    pub(crate) fn found(&mut self, mut search: Search, result: Result<Plan, String>) {
        self.searching = None;
        let gone = match search.way {
            Some(Way::There(id)) => self.unlinked.contains(&id),
            Some(Way::Back(id)) => self.gone_backs.contains(&id),
            None => false,
        };
        if gone {
            search.way = None;
        }
        self.unlinked.clear();
        self.gone_backs.clear();
        match result {
            Err(error) => self.status.error = Some(format!("the search failed: {error}")),
            Ok(plan) if plan.found.is_empty() => {
                self.status.error = Some(
                    "Transitous found no trip: try another time or a later departure".to_owned(),
                );
            }
            Ok(Plan { found, edges }) => {
                self.results = Some(Results {
                    search,
                    found,
                    edges,
                    cursor: 0,
                });
                if self.overlay.is_none() {
                    self.cursor = 0;
                    self.pane = Pane::Detail;
                }
            }
        }
    }

    /// `j` and `k` in the right pane move over the results.
    pub(super) fn move_result(&mut self, step: isize) {
        if !self.on_search() {
            return;
        }
        if let Some(results) = &mut self.results {
            let last = results.found.len().saturating_sub(1);
            results.cursor = results.cursor.saturating_add_signed(step).min(last);
        }
    }

    /// The result under the cursor of the shown results.
    pub(crate) fn selected_result(&self) -> Option<&Found> {
        let results = self.shown_results()?;
        results.found.get(results.cursor)
    }

    /// `a`: saves the result under the cursor. The result of a search that `gt` filled links
    /// to its adventure, and the result of `R` becomes the way back of its transport. An
    /// adventure with a transport and a transport with a way back ask first. A result that
    /// equals a saved way is not saved again.
    pub(super) fn save_result(&mut self) -> Option<Command> {
        let Some(results) = self.shown_results() else {
            "a saves a result: s searches".clone_into(&mut self.status.text);
            return None;
        };
        let found = results.found.get(results.cursor)?;
        let search = &results.search;
        let saved = self
            .transports
            .iter()
            .flat_map(|transport| [Some(&transport.there), transport.back.as_ref()])
            .flatten()
            .any(|trip| {
                trip.itinerary.departure == found.itinerary.departure
                    && trip.itinerary.arrival == found.itinerary.arrival
                    && trip.origin == search.origin
                    && trip.destination == search.destination
            });
        if saved {
            "This result is already saved.".clone_into(&mut self.status.text);
            return None;
        }
        let draft = Box::new(TripDraft {
            origin: search.origin.clone(),
            destination: search.destination.clone(),
            itinerary: found.itinerary.clone(),
            json: found.json.clone(),
            neighbours: results.neighbours(),
        });
        let (way, back) = (search.way, search.back.clone());
        let replaced = match way {
            Some(Way::There(id)) => self.transport_of(id).map(|old| {
                let name = self.adventure(id).map_or("", |adventure| &adventure.name);
                format!(
                    "\"{name}\" has the transport {}. Replace it?",
                    format::route(&old.there, &self.zone)
                )
            }),
            Some(Way::Back(id)) => self
                .transport(id)
                .and_then(|transport| transport.back.as_ref())
                .map(|back| {
                    format!(
                        "The transport has the way back {}. Replace it?",
                        format::route(back, &self.zone)
                    )
                }),
            None => None,
        };
        self.ask_or_run(Command::Save(draft, way, back), replaced)
    }

    /// Runs `command` at once without `question`, else asks `question` first.
    pub(super) fn ask_or_run(
        &mut self,
        command: Command,
        question: Option<String>,
    ) -> Option<Command> {
        let Some(text) = question else {
            return Some(command);
        };
        self.overlay = Some(Overlay::Question(Question {
            text,
            ask: Ask::Replace(Box::new(command)),
        }));
        None
    }

    /// After a save: the way there of a search there and back searches the way back of the new
    /// transport `id` at once, with the date and the time of `back`. The way there of a search
    /// that `gt` filled fills the search of the way back. A saved way back ends the target of
    /// `R`.
    pub(crate) fn saved(
        &mut self,
        way: Option<Way>,
        id: TransportId,
        back: Option<Spoken>,
    ) -> Option<Command> {
        let name = self
            .transport(id)
            .and_then(|transport| self.transport_adventure(transport))
            .map_or_else(String::new, |adventure| {
                format!(" of \"{}\"", adventure.name)
            });
        if let Some(Way::Back(_)) = way {
            // The way back is done: the next search of the fields makes a new transport.
            self.form.target = None;
            self.status.text = format!("saved the way back{name}");
            return None;
        }
        self.status.text = match way {
            Some(Way::There(_)) => format!("saved the way there{name}"),
            _ => "saved the transport".to_owned(),
        };
        if let Some(back) = back {
            if !self.search_back(id, Some(&back)) {
                return None;
            }
            let saved = std::mem::take(&mut self.status.text);
            let command = self.enter_search();
            if command.is_some() {
                self.status.text = format!("{saved}: searching the way back");
            }
            return command;
        }
        if way.is_some_and(|way| {
            self.form
                .target
                .as_ref()
                .is_some_and(|target| target.way == way)
        }) && self.search_back(id, None)
        {
            self.status.text = format!("saved the way there{name}: Enter searches the way back");
        }
        None
    }
}

impl Results {
    /// The JSON of the connections before and after the result under the cursor: the rows
    /// around it, and at an end of the list the edge of the search.
    fn neighbours(&self) -> Neighbours<String> {
        let json = |found: Option<&Found>| found.map(|found| found.json.clone());
        let earlier = match self.cursor.checked_sub(1) {
            Some(index) => self.found.get(index),
            None => self.edges.earlier.as_ref(),
        };
        let later = self
            .found
            .get(self.cursor + 1)
            .or(self.edges.later.as_ref());
        Neighbours {
            earlier: json(earlier),
            later: json(later),
        }
    }
}
