//! The add dialog of `a`: the text field in the message row, then the list of results in the
//! weather pane. Two numbers with a comma add the place at once. Other text goes to the search.

use crossterm::event::{KeyCode, KeyEvent};
use tuilibr::text_field::TextField;

use crate::{
    geo::{coordinates, search::Hit},
    model::{Place, PlaceId},
    tui::weather::app::{App, Command, Overlay, filter::edit_text},
};

/// The results of one search, and the selected one.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Search {
    /// The text that the user sent. An answer for another text is old.
    pub(crate) query: String,
    /// `None` while the search runs.
    pub(crate) hits: Option<Vec<Hit>>,
    pub(crate) cursor: usize,
}

impl App {
    /// `a`: opens the text field with the prompt `add:`.
    pub(super) fn start_add(&mut self) {
        self.input = TextField::default();
        self.search = None;
        self.overlay = Some(Overlay::Add);
    }

    /// Closes the add dialog and its results.
    fn close_add(&mut self) {
        self.search = None;
        self.overlay = None;
    }

    /// A key of the add dialog. While the results show, `j` and `k` select and Enter adds.
    pub(super) fn add_key(&mut self, key: KeyEvent) -> Option<Command> {
        if self.search.is_some() {
            return self.results_key(key);
        }
        match key.code {
            KeyCode::Esc => {
                self.close_add();
                None
            }
            KeyCode::Enter => self.submit_add(),
            _ => {
                edit_text(&mut self.input, &key);
                None
            }
        }
    }

    /// Coordinates add the place. Any other text starts the search. An empty text does nothing.
    fn submit_add(&mut self) -> Option<Command> {
        let text = self.input.text().trim().to_owned();
        if text.is_empty() {
            return None;
        }
        match coordinates::of_text(&text) {
            Some(Ok(coordinates)) => {
                let place = Place::at(coordinates.latitude, coordinates.longitude);
                return self.add_place(&place, true);
            }
            Some(Err(error)) => {
                self.status.error = Some(format!("{error:#}"));
                self.close_add();
                return None;
            }
            None => {}
        }
        self.search = Some(Search {
            query: text.clone(),
            hits: None,
            cursor: 0,
        });
        Some(Command::Search(text))
    }

    fn results_key(&mut self, key: KeyEvent) -> Option<Command> {
        if key.code == KeyCode::Esc {
            self.close_add();
            return None;
        }
        let search = self.search.as_mut()?;
        let last = search
            .hits
            .as_ref()
            .map_or(0, |hits| hits.len().saturating_sub(1));
        match key.code {
            KeyCode::Char('j') | KeyCode::Down => search.cursor = (search.cursor + 1).min(last),
            KeyCode::Char('k') | KeyCode::Up => search.cursor = search.cursor.saturating_sub(1),
            KeyCode::Enter => {
                let place = search.hits.as_ref()?.get(search.cursor)?.to_place();
                return self.add_place(&place, false);
            }
            _ => {}
        }
        None
    }

    /// The answer of a search. An answer for another text is old and changes nothing. The
    /// result is `true` if the screen changed.
    pub(crate) fn search_finished(
        &mut self,
        query: &str,
        result: Result<Vec<Hit>, String>,
    ) -> bool {
        let Some(search) = self.search.as_mut().filter(|search| search.query == query) else {
            return false;
        };
        match result {
            Ok(hits) if hits.is_empty() => {
                self.status.text = format!("No place found for {query}. Try another name.");
                self.close_add();
            }
            Ok(hits) => search.hits = Some(hits),
            Err(error) => {
                self.status.error = Some(format!("Open-Meteo did not answer: {error}"));
                self.close_add();
            }
        }
        true
    }

    /// Puts the place at the end of its group and selects it. A place that is in the list
    /// already is an error.
    fn add_place(&mut self, place: &Place, lookup: bool) -> Option<Command> {
        self.close_add();
        if self.has_place(&place.id()) {
            self.status.error = Some(format!("{} is in the list already.", place.title()));
            return None;
        }
        Some(self.push_place(place, lookup))
    }

    /// `true` when a place with the id `id` is in the list.
    pub(super) fn has_place(&self, id: &PlaceId) -> bool {
        self.places.iter().any(|known| known.id() == *id)
    }

    /// Puts a new place at the end of its group, selects it and asks the session for the store
    /// and the forecast. A filter clears, so the new place shows. The add dialog and `gw` of the
    /// Routes tab share it.
    pub(super) fn push_place(&mut self, place: &Place, lookup: bool) -> Command {
        let id = place.id();
        if !self.filter.is_empty() {
            self.set_filter("");
        }
        self.keep_selection(|app| app.places.push(place.clone()));
        let index = self
            .order
            .iter()
            .position(|&entry| self.places[entry].id() == id)
            .unwrap_or(self.place_cursor);
        self.select_place(index);
        self.focus_places();
        self.status.text = format!("added {}", place.title());
        Command::Added { id, lookup }
    }
}
