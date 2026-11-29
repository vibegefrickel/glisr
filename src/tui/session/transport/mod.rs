//! The session of the Transport tab: the keys, the place search and the search of Transitous in
//! tasks, and the writes of the transports through the store, one transaction each. The
//! transports load again after each write.

#[cfg(test)]
mod tests;

use std::time::Duration;

use crossterm::event::{Event, KeyCode, KeyEventKind, KeyModifiers};
use jiff::tz::TimeZone;
use tokio::sync::mpsc;

use crate::{
    config::Config,
    geo::search as place_search,
    http,
    model::{Adventure, AdventureId, Attachment, Coordinate, Direction, Place, TripDraft, TripId},
    msg::Msg,
    store::Store,
    transit::{self, Search},
    tui::{
        command::CommandLine,
        links::{Navigate, PackingList},
        session::{
            command::{CommandTab, NOTHING_SELECTED, yes},
            mouse_acts,
        },
        transport::{
            app::{App, Command, Mode, Overlay},
            keys::{Action, KeyMap},
        },
        web::{self, OpenUrl},
    },
};

/// A search of Transitous plans a whole day of rides, so it gets more time than a small request.
const TIMEOUT: Duration = Duration::from_secs(30);
/// A single small request, as the place search of the Weather tab.
const PLACE_TIMEOUT: Duration = Duration::from_secs(10);

/// The app state plus what the tab needs for the searches and the writes.
pub(crate) struct Session {
    store: Store,
    tx: mpsc::UnboundedSender<Msg>,
    pub(crate) app: App,
    keys: KeyMap,
    /// `gr` and `gp` ask the loop for another tab. The loop takes the request after the key.
    navigation: Option<Navigate>,
    /// Opens a URL in the browser. The tests put a function here that opens no browser.
    open_url: OpenUrl,
    /// The server of Transitous. A test points it at its test server.
    pub(crate) site: String,
    /// The place search of Open-Meteo. A test points it at its test server.
    pub(crate) place_site: String,
}

impl Session {
    /// The tab starts with the adventures and the transports of the store.
    pub(crate) fn new(
        config: &Config,
        store: Store,
        adventures: Vec<Adventure>,
        tx: mpsc::UnboundedSender<Msg>,
    ) -> Self {
        let mut session = Self {
            store,
            tx,
            app: App::new(adventures, config.layout, TimeZone::system()),
            keys: KeyMap::default(),
            navigation: None,
            open_url: web::open_in_browser,
            site: transit::SITE.to_owned(),
            place_site: place_search::BASE_URL.to_owned(),
        };
        session.reload_trips();
        session
    }

    /// `true` while the search, a question, a picker or the help takes the keys.
    pub(crate) const fn takes_letters(&self) -> bool {
        self.app.takes_letters()
    }

    /// The request of the last key for another tab, one time.
    pub(crate) const fn take_navigation(&mut self) -> Option<Navigate> {
        self.navigation.take()
    }

    /// `gt` of the Routes tab: the first linked transport of the adventure, else the search of
    /// its outbound trip.
    pub(crate) fn open_adventure(&mut self, id: AdventureId) {
        let command = self.app.open_adventure(id);
        self.run(command);
    }

    /// The tab goes away: a pending first key of a pair drops.
    pub(crate) fn left_tab(&mut self) {
        self.keys.reset();
    }

    /// Another tab shows: the search gives the keys back and keeps its texts.
    pub(crate) fn leave(&mut self) {
        if self.app.overlay == Some(Overlay::Search) {
            self.app.overlay = None;
        }
    }

    /// Takes the adventures of the Routes tab, the places of the Weather tab and the packing
    /// lists of the Gear tab. The transports load again, because the Routes tab can remove or
    /// merge an adventure with linked transports.
    pub(crate) fn share(
        &mut self,
        adventures: &[Adventure],
        places: &[Place],
        lists: &[PackingList],
    ) {
        self.app.set_adventures(adventures.to_vec());
        self.app.places = places.to_vec();
        self.app.lists = lists.to_vec();
        self.reload_trips();
    }

    /// When the user quits, the result is `true`.
    pub(crate) fn on_event(&mut self, event: &Event) -> bool {
        let key = match event {
            Event::Key(key) => key,
            Event::Mouse(mouse) if mouse_acts(mouse.kind) && !self.app.takes_letters() => {
                self.app.mouse(*mouse);
                return false;
            }
            // A click closes the help, and the waiting hits of a place can open then.
            Event::Mouse(mouse) if mouse_acts(mouse.kind) && self.app.mode() == Mode::Help => {
                self.app.overlay = None;
                self.app.open_ready();
                return false;
            }
            _ => return false,
        };
        if key.kind == KeyEventKind::Release {
            return false;
        }
        // `Ctrl-c` quits in every mode, in the search too.
        if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
            return true;
        }
        self.app.status.clear();
        let command = match self.app.mode() {
            Mode::Help => {
                self.app.overlay = None;
                None
            }
            Mode::Pick => self.app.pick_key(key),
            Mode::Edit => self.app.search_key(key),
            Mode::Confirm => self.app.question_key(key),
            Mode::Normal | Mode::Command => {
                let Some(action) = self.keys.action(*key) else {
                    return false;
                };
                self.app.apply(action)
            }
        };
        let quit = self.run(command);
        // A question or the help that closed lets the waiting hits of a place open.
        self.app.open_ready();
        quit
    }

    /// Runs the work that the app asked for. When the user quits, the result is `true`.
    fn run(&mut self, command: Option<Command>) -> bool {
        match command {
            Some(Command::Quit) => return true,
            Some(Command::FindPlace(query)) => self.start_place_search(query),
            Some(Command::FindStops { query, at }) => self.start_stop_search(query, at),
            Some(Command::Search(search)) => self.start_search(*search),
            Some(Command::Save(draft, attachment)) => self.save(&draft, attachment),
            Some(Command::Remove(id)) => {
                self.write(self.store.remove_trip(id), "removed the transport");
            }
            Some(Command::Attach(id, attachment)) => {
                let text = self.link_text(attachment);
                self.write(self.store.attach_trip(id, attachment), &text);
            }
            Some(Command::Detach(id)) => self.detach(id),
            Some(Command::Open(url)) => match web::open(self.open_url, &url) {
                Ok(text) => self.app.status.text = text,
                Err(error) => self.app.status.error = Some(error),
            },
            Some(Command::Navigate(request)) => self.navigation = Some(request),
            None => {}
        }
        false
    }

    /// Asks the place search of Open-Meteo in a task, as the Weather tab and `ob` do. The answer
    /// comes back as `Msg::TransportPlacesFound`.
    fn start_place_search(&self, query: String) {
        let site = self.place_site.clone();
        let tx = self.tx.clone();
        tokio::spawn(async move {
            let result = async {
                let client = http::http_client(PLACE_TIMEOUT)?;
                place_search::search(&client, &site, &query).await
            }
            .await
            .map_err(|error| format!("{error:#}"));
            if tx
                .send(Msg::TransportPlacesFound { query, result })
                .is_err()
            {
                tracing::debug!("the loop ended before the place search of a transport");
            }
        });
    }

    /// Asks Transitous for the stops near the track end `at` in a task. The answer comes back as
    /// `Msg::TransportPlacesFound` of `query`.
    fn start_stop_search(&self, query: String, at: Coordinate) {
        let site = self.site.clone();
        let tx = self.tx.clone();
        tokio::spawn(async move {
            let result = async {
                let client = http::http_client(PLACE_TIMEOUT)?;
                transit::stops::stops(&client, &site, at).await
            }
            .await
            .map_err(|error| format!("{error:#}"));
            if tx
                .send(Msg::TransportPlacesFound { query, result })
                .is_err()
            {
                tracing::debug!("the loop ended before the stop search of a transport");
            }
        });
    }

    /// Asks Transitous in a task. The answer comes back as `Msg::TripsFound`.
    fn start_search(&mut self, search: Search) {
        self.app.searching = Some(search.clone());
        let site = self.site.clone();
        let tx = self.tx.clone();
        tokio::spawn(async move {
            let result = async {
                let client = http::http_client(TIMEOUT)?;
                transit::plan(&client, &site, &search.query).await
            }
            .await
            .map_err(|error| format!("{error:#}"));
            let message = Msg::TripsFound {
                search: Box::new(search),
                result,
            };
            if tx.send(message).is_err() {
                tracing::debug!("the loop ended before the search of a trip");
            }
        });
    }

    /// Takes the answer of the running search or place search. An answer of another search
    /// changes nothing.
    pub(crate) fn on_message(&mut self, message: Msg) -> bool {
        match message {
            Msg::TripsFound { search, result } => {
                if self.app.searching.as_ref() != Some(&*search) {
                    return false;
                }
                self.app.found(*search, result);
            }
            Msg::TransportPlacesFound { query, result } => {
                if self
                    .app
                    .lookup
                    .as_ref()
                    .is_none_or(|lookup| lookup.query != query)
                {
                    return false;
                }
                let command = self.app.places_found(&query, result);
                self.run(command);
            }
            _ => return false,
        }
        true
    }

    /// `a` on a result: saves the transport, then loads the transports again. A linked
    /// transport sets the dates of its adventure. The outbound trip of a search of `gt` fills
    /// the search of the return trip.
    fn save(&mut self, draft: &TripDraft, attachment: Option<Attachment>) {
        match self.store.save_trip(draft, attachment) {
            Ok(_) => {
                self.reload_trips();
                if let Some(attachment) = attachment {
                    self.date_adventure(attachment, draft);
                }
                let command = self.app.saved(attachment);
                self.run(command);
            }
            Err(error) => self.app.status.error = Some(format!("{error:#}")),
        }
    }

    /// The outbound trip starts an adventure without dates on its day, an overnighter to the
    /// next day. The return trip ends an adventure with a start on its day. The Routes tab
    /// reads the dates at the next change of the tab.
    fn date_adventure(&mut self, attachment: Attachment, draft: &TripDraft) {
        let Some(adventure) = self.app.adventure(attachment.adventure) else {
            return;
        };
        let day = draft
            .itinerary
            .departure
            .to_zoned_datetime(self.app.zone.clone())
            .date();
        let dates = match (attachment.direction, adventure.start_date) {
            (Direction::Outbound, None) => day.tomorrow().ok().map(|end| (day, end)),
            (Direction::Return, Some(start)) if day >= start && adventure.end_date != Some(day) => {
                Some((start, day))
            }
            _ => None,
        };
        let Some((start, end)) = dates else {
            return;
        };
        if let Err(error) = self
            .store
            .set_dates(attachment.adventure, Some((start, end)))
        {
            self.app.status.error = Some(format!("{error:#}"));
            return;
        }
        if let Some(adventure) = self
            .app
            .adventures
            .iter_mut()
            .find(|adventure| adventure.id == attachment.adventure)
        {
            adventure.start_date = Some(start);
            adventure.end_date = Some(end);
        }
    }

    /// `A` on a linked transport: the link goes, and the transport stays.
    fn detach(&mut self, id: TripId) {
        let name = self
            .app
            .trips
            .iter()
            .find(|trip| trip.id == id)
            .and_then(|trip| self.app.trip_adventure(trip))
            .map_or_else(String::new, |adventure| adventure.name.clone());
        self.write(
            self.store.detach_trip(id),
            &format!("unlinked the transport from \"{name}\""),
        );
    }

    /// The message after a link to `attachment`.
    fn link_text(&self, attachment: Attachment) -> String {
        let name = self
            .app
            .adventure(attachment.adventure)
            .map_or("", |adventure| adventure.name.as_str());
        format!(
            "linked the transport to \"{name}\" as its {} trip",
            attachment.direction.key()
        )
    }

    /// Shows `text` after a write, or its error, and loads the transports again.
    fn write(&mut self, result: anyhow::Result<()>, text: &str) {
        match result {
            Ok(()) => {
                text.clone_into(&mut self.app.status.text);
                self.reload_trips();
            }
            Err(error) => self.app.status.error = Some(format!("{error:#}")),
        }
    }

    /// Reads the transports of the store. An error keeps the old ones and shows in the message
    /// row.
    fn reload_trips(&mut self) {
        match self.store.trips() {
            Ok(trips) => self.app.set_trips(trips),
            Err(error) => self.app.status.error = Some(format!("{error:#}")),
        }
    }
}

impl CommandTab for Session {
    fn command_line(&mut self) -> Option<&mut CommandLine> {
        match &mut self.app.overlay {
            Some(Overlay::Command(line)) => Some(line),
            _ => None,
        }
    }

    fn open_command_line(&mut self) -> bool {
        if self.app.overlay.is_some() {
            return false;
        }
        self.keys.reset();
        self.app.status.clear();
        self.app.overlay = Some(Overlay::Command(CommandLine::default()));
        true
    }

    fn close_command_line(&mut self) {
        self.app.overlay = None;
    }

    /// The waiting hits of a place open after the command, as after a question.
    fn after_command(&mut self) {
        self.app.open_ready();
    }

    fn show_commands(&mut self) {
        self.app.overlay = Some(Overlay::Commands);
    }

    /// `x`: the selected transport.
    fn delete(&mut self, ask: bool) {
        self.app.status.clear();
        if self.app.selected_trip().is_none() {
            NOTHING_SELECTED.clone_into(&mut self.app.status.text);
            return;
        }
        let command = self.app.apply(Action::Remove);
        self.run(command);
        if !ask && self.app.mode() == Mode::Confirm {
            let command = self.app.question_key(&yes());
            self.run(command);
        }
    }

    fn command_error(&mut self, text: String) {
        self.app.status.error = Some(text);
    }
}
