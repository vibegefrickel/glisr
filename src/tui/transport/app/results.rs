//! The results of a search in the right pane: the end of the search, the cursor over the
//! itineraries, and `a`, which saves one as a transport.

use crate::{
    model::{Attachment, Direction, TripDraft},
    transit::{Found, Search},
    tui::transport::{
        app::{App, Ask, Command, Pane, Pending, Question, Results},
        format,
    },
};

impl App {
    /// The end of the search of the session. The results show at the search, and the right
    /// pane takes the focus when no overlay is open. An error or no result shows in the message
    /// row.
    pub(crate) fn found(&mut self, mut search: Search, result: Result<Vec<Found>, String>) {
        self.searching = None;
        if search
            .attachment
            .is_some_and(|attachment| self.unlinked.contains(&attachment.adventure))
        {
            search.attachment = None;
        }
        self.unlinked.clear();
        match result {
            Err(error) => self.status.error = Some(format!("the search failed: {error}")),
            Ok(found) if found.is_empty() => {
                self.status.error = Some(
                    "Transitous found no trip: try another time or a later departure".to_owned(),
                );
            }
            Ok(found) => {
                self.results = Some(Results {
                    search,
                    found,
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
    /// to its adventure, and a taken direction asks first. A result that equals a saved
    /// transport is not saved again.
    pub(super) fn save_result(&mut self) -> Option<Command> {
        let Some(results) = self.shown_results() else {
            "a saves a result: s searches".clone_into(&mut self.status.text);
            return None;
        };
        let found = results.found.get(results.cursor)?;
        let search = &results.search;
        if self.trips.iter().any(|trip| {
            trip.itinerary.departure == found.itinerary.departure
                && trip.itinerary.arrival == found.itinerary.arrival
                && trip.origin == search.origin
                && trip.destination == search.destination
        }) {
            "This result is already saved.".clone_into(&mut self.status.text);
            return None;
        }
        let draft = Box::new(TripDraft {
            origin: results.search.origin.clone(),
            destination: results.search.destination.clone(),
            itinerary: found.itinerary.clone(),
            json: found.json.clone(),
        });
        match results.search.attachment {
            Some(attachment) => self.link_or_ask(Pending::Result(draft), attachment),
            None => Some(Command::Save(draft, None)),
        }
    }

    /// Links `pending` to `attachment`. When another transport holds that direction, a question
    /// asks first.
    pub(super) fn link_or_ask(
        &mut self,
        pending: Pending,
        attachment: Attachment,
    ) -> Option<Command> {
        let holder = self
            .attached(attachment)
            .filter(|holder| pending != Pending::Saved(holder.id));
        let Some(holder) = holder else {
            return Some(pending.command(attachment));
        };
        let name = self
            .adventure(attachment.adventure)
            .map_or("", |adventure| adventure.name.as_str());
        let text = format!(
            "\"{name}\" has the {} transport {}. Replace it?",
            attachment.direction.key(),
            format::route(holder, &self.zone)
        );
        self.overlay = Some(crate::tui::transport::app::Overlay::Question(Question {
            text,
            ask: Ask::Replace(pending, attachment),
        }));
        None
    }

    /// After a save: the outbound trip of a search that `gt` filled fills the search of the
    /// return trip, from the end of the track to home. The command asks for the stops near the
    /// end of the track.
    pub(crate) fn saved(&mut self, attachment: Option<Attachment>) -> Option<Command> {
        let Some(attachment) = attachment else {
            "saved the transport".clone_into(&mut self.status.text);
            return None;
        };
        let name = self
            .adventure(attachment.adventure)
            .map_or_else(String::new, |adventure| adventure.name.clone());
        self.status.text = format!(
            "saved the {} transport of \"{name}\"",
            attachment.direction.key()
        );
        if attachment.direction == Direction::Outbound
            && self
                .form
                .target
                .as_ref()
                .is_some_and(|target| target.attachment == attachment)
            && self
                .attached(Attachment {
                    direction: Direction::Return,
                    ..attachment
                })
                .is_none()
            && let Some(command) = self.fill_search(attachment.adventure, Direction::Return)
        {
            self.status.text =
                format!("saved the outbound transport of \"{name}\": Enter searches the return");
            return Some(command);
        }
        None
    }
}
