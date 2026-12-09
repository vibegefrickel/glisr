//! The session of the Transport tab: the keys, the place search and the search of Transitous in
//! tasks, and the writes of the transports through the store, one transaction each. The
//! transports load again after each write.

#[cfg(test)]
mod tests;

use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use crossterm::event::{Event, KeyCode, KeyEventKind, KeyModifiers};
use jiff::tz::TimeZone;
use tokio::sync::mpsc;
use tuilibr::time::Spoken;

use crate::{
    config::Config,
    geo::search::Hit,
    http,
    model::{Adventure, AdventureId, Place, TransportId, TripDraft, Way},
    msg::Msg,
    store::{Shown, Store},
    transit::{self, Search},
    tui::{
        command::{Command as LineCommand, CommandLine},
        links::{Navigate, PackingList},
        session::{
            command::{CommandTab, NOTHING_SELECTED, yes},
            editor, mouse_acts, task,
        },
        tabs::Tab,
        transport::{
            app::{App, Command, Mode, Overlay},
            keys::Action,
        },
        web::{self, OpenUrl},
    },
};

/// A search of Transitous plans a whole day of rides, so it gets more time than a small request.
const TIMEOUT: Duration = Duration::from_secs(30);
/// A single small request: the geocoder and the stops near a point.
const PLACE_TIMEOUT: Duration = Duration::from_secs(10);

/// The app state plus what the tab needs for the searches and the writes.
pub(crate) struct Session {
    store: Store,
    tx: mpsc::UnboundedSender<Msg>,
    pub(crate) app: App,
    /// `gr` and `gp` ask the loop for another tab. The loop takes the request after the key.
    navigation: Option<Navigate>,
    /// Opens a URL in the browser. The tests put a function here that opens no browser.
    open_url: OpenUrl,
    /// The server of Transitous, for the geocoder, the stops and the plan. A test points it at
    /// its test server.
    pub(crate) site: String,
    /// The directory of the sheets of `:sheet`.
    sheets_dir: PathBuf,
    /// Opens a written sheet in the viewer. A test opens nothing.
    pub(super) open_sheet: fn(&Path) -> std::io::Result<()>,
}

impl Session {
    /// The tab starts with the adventures and the transports of the store.
    pub(crate) fn new(
        config: &Config,
        store: Store,
        adventures: Vec<Adventure>,
        tx: mpsc::UnboundedSender<Msg>,
        sheets_dir: PathBuf,
    ) -> Self {
        let mut app = App::new(adventures, config.layout, TimeZone::system());
        app.fares = config.transport;
        let mut session = Self {
            store,
            tx,
            app,
            navigation: None,
            open_url: web::open_in_browser,
            site: transit::SITE.to_owned(),
            sheets_dir,
            open_sheet: crate::sheet::open,
        };
        session.reload_transports();
        session
    }

    /// `:sheet`: writes the sheet of the right pane, the selected transport or else the results
    /// of the search, as `draw_detail` shows them, and opens it.
    fn write_sheet(&mut self) {
        use crate::sheet::{self, transport::Shown};
        let app = &self.app;
        let shown = match app.selected_transport() {
            Some(transport) => Some(Shown::Transport {
                transport,
                adventure: transport
                    .adventure
                    .and_then(|id| app.adventure(id))
                    .map(|adventure| adventure.name.as_str()),
            }),
            None => app.results.as_ref().map(|results| Shown::Results {
                search: &results.search,
                found: &results.found,
            }),
        };
        let written = sheet::write_transport(shown, &app.zone, &self.sheets_dir)
            .map_err(|error| format!("{error:#}"));
        let status = &mut self.app.status;
        editor::open_sheet(
            self.open_sheet,
            written,
            (&mut status.text, &mut status.error),
        );
    }

    /// `true` while the search, a question, a picker or the help takes the keys.
    pub(crate) const fn takes_letters(&self) -> bool {
        self.app.takes_letters()
    }

    /// The request of the last key for another tab, one time.
    pub(crate) const fn take_navigation(&mut self) -> Option<Navigate> {
        self.navigation.take()
    }

    /// `gt` of the Routes tab: the search of the way there or of the way back of the adventure,
    /// else its transport.
    pub(crate) fn open_adventure(&mut self, id: AdventureId) {
        let command = self.app.open_adventure(id);
        self.run(command);
    }

    /// The tab goes away: a pending first key of a pair drops.
    pub(crate) const fn left_tab(&mut self) {
        self.app.keys.reset();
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
        // The tab reads no POI and no area, so the copy leaves them out.
        let mut adventures = adventures.to_vec();
        for track in adventures
            .iter_mut()
            .flat_map(|adventure| &mut adventure.tracks)
        {
            track.pois = Vec::new();
            track.areas = Vec::new();
        }
        self.app.set_adventures(adventures);
        self.app.places = places.to_vec();
        self.app.lists = lists.to_vec();
        self.reload_transports();
    }

    /// When the user quits, the result is `true`.
    pub(crate) fn on_event(&mut self, event: &Event) -> bool {
        // A click or the wheel drops the first key of a pair.
        if let Event::Mouse(mouse) = event
            && mouse_acts(mouse.kind)
        {
            self.app.keys.reset();
        }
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
                self.app.help_key(key);
                None
            }
            Mode::Pick => self.app.pick_key(key),
            Mode::Edit => self.app.search_key(key),
            Mode::Confirm => self.app.question_key(key),
            Mode::Normal | Mode::Command => {
                let Some(action) = self.app.keys.action(*key) else {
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
    #[expect(
        closure_returning_async_block,
        reason = "an async closure cannot bound its future as Send on stable Rust"
    )]
    fn run(&mut self, command: Option<Command>) -> bool {
        match command {
            Some(Command::Quit) => return true,
            Some(Command::FindPlace(query)) => {
                self.start_lookup(
                    query.clone(),
                    self.site.clone(),
                    move |client, site| async move {
                        transit::stops::geocode(&client, &site, &query).await
                    },
                    "the loop ended before the place search of a transport",
                );
            }
            Some(Command::FindStops { query, at }) => self.start_lookup(
                query,
                self.site.clone(),
                move |client, site| async move { transit::stops::stops(&client, &site, at).await },
                "the loop ended before the stop search of a transport",
            ),
            Some(Command::Search(search)) => self.start_search(*search),
            Some(Command::Save(draft, way, back)) => self.save(&draft, way, back),
            Some(Command::Remove(id)) => {
                self.write(self.store.remove_transport(id), "removed the transport");
            }
            Some(Command::Link(id, adventure)) => {
                let name = self
                    .app
                    .adventure(adventure)
                    .map_or("", |adventure| adventure.name.as_str());
                let text = format!("linked the transport to \"{name}\"");
                self.write(self.store.link_transport(id, self.shown(adventure)), &text);
            }
            Some(Command::Unlink(id)) => self.unlink(id),
            Some(Command::Open(url)) => editor::open_url(
                self.open_url,
                &url,
                &mut self.app.status.text,
                &mut self.app.status.error,
            ),
            Some(Command::Navigate(request)) => self.navigation = Some(request),
            None => {}
        }
        false
    }

    /// Asks for places or stops in a task. The answer comes back as
    /// `Msg::TransportPlacesFound` of `query`.
    fn start_lookup<F, Fut>(&self, query: String, site: String, fetch: F, loop_ended: &'static str)
    where
        F: FnOnce(reqwest::Client, String) -> Fut + Send + 'static,
        Fut: Future<Output = anyhow::Result<Vec<Hit>>> + Send + 'static,
    {
        let tx = self.tx.clone();
        tokio::spawn(async move {
            let result = task::caught(async move {
                let client = http::http_client(PLACE_TIMEOUT)?;
                fetch(client, site).await
            })
            .await;
            if tx
                .send(Msg::TransportPlacesFound { query, result })
                .is_err()
            {
                tracing::debug!("{loop_ended}");
            }
        });
    }

    /// Asks Transitous in a task. The answer comes back as `Msg::TripsFound`.
    fn start_search(&mut self, search: Search) {
        self.app.searching = Some(search.clone());
        let site = self.site.clone();
        let tx = self.tx.clone();
        let query = search.query;
        tokio::spawn(async move {
            let result = task::caught(async move {
                let client = http::http_client(TIMEOUT)?;
                transit::plan(&client, &site, &query).await
            })
            .await;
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

    /// `a` on a result: saves the way, then loads the transports again. A linked transport sets
    /// the dates of its adventure. The way there of a search there and back searches the way
    /// back, and the way there of a search of `gt` fills its search.
    fn save(&mut self, draft: &TripDraft, way: Option<Way>, back: Option<Spoken>) {
        let saved = match way {
            Some(Way::Back(id)) => self.store.save_way_back(id, draft).map(|()| id),
            Some(Way::There(adventure)) => self
                .store
                .save_transport(draft, Some(self.shown(adventure))),
            None => self.store.save_transport(draft, None),
        };
        match saved {
            Ok(id) => {
                self.reload_transports();
                if let Some(way) = way {
                    self.date_adventure(way, id, draft);
                }
                let command = self.app.saved(way, id, back);
                self.run(command);
            }
            Err(error) => self.app.status.error = Some(format!("{error:#}")),
        }
    }

    /// The way there starts an adventure without dates on its day, an overnighter to the next
    /// day. The way back ends an adventure with a start on its day. The Routes tab reads the
    /// dates at the next change of the tab.
    fn date_adventure(&mut self, way: Way, id: TransportId, draft: &TripDraft) {
        let Some(adventure) = self
            .app
            .transport(id)
            .and_then(|transport| self.app.transport_adventure(transport))
        else {
            return;
        };
        // The dates of a trip in parts stay: a write of one range replaces the parts.
        if !adventure.parts.is_empty() {
            return;
        }
        let day = draft
            .itinerary
            .departure
            .to_zoned_datetime(self.app.zone.clone())
            .date();
        let dates = match (way, adventure.start_date) {
            (Way::There(_), None) => day.tomorrow().ok().map(|end| (day, end)),
            (Way::Back(_), Some(start)) if day >= start && adventure.end_date != Some(day) => {
                Some((start, day))
            }
            _ => None,
        };
        let Some((start, end)) = dates else {
            return;
        };
        let shown = Shown {
            id: adventure.id,
            name: Some(adventure.name.clone()),
        };
        let adventure = adventure.id;
        if let Err(error) = self.store.set_dates(shown, Some((start, end))) {
            self.app.status.error = Some(format!("{error:#}"));
            return;
        }
        if let Some(adventure) = self
            .app
            .adventures
            .iter_mut()
            .find(|candidate| candidate.id == adventure)
        {
            adventure.start_date = Some(start);
            adventure.end_date = Some(end);
        }
    }

    /// The adventure with the name that the tab shows, so the store refuses a row that another
    /// process gave its id.
    fn shown(&self, id: AdventureId) -> Shown {
        Shown {
            id,
            name: self
                .app
                .adventure(id)
                .map(|adventure| adventure.name.clone()),
        }
    }

    /// `A` on a linked transport: the link goes, and the transport stays.
    fn unlink(&mut self, id: TransportId) {
        let name = self
            .app
            .transport(id)
            .and_then(|transport| self.app.transport_adventure(transport))
            .map_or_else(String::new, |adventure| adventure.name.clone());
        self.write(
            self.store.unlink_transport(id),
            &format!("unlinked the transport from \"{name}\""),
        );
    }

    /// Shows `text` after a write, or its error, and loads the transports again.
    fn write(&mut self, result: anyhow::Result<()>, text: &str) {
        match result {
            Ok(()) => {
                text.clone_into(&mut self.app.status.text);
                self.reload_transports();
            }
            Err(error) => self.app.status.error = Some(format!("{error:#}")),
        }
    }

    /// Reads the transports of the store. An error keeps the old ones and shows in the message
    /// row.
    fn reload_transports(&mut self) {
        match self.store.transports() {
            Ok(transports) => self.app.set_transports(transports),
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
        self.app.keys.reset();
        self.app.status.clear();
        self.app.overlay = Some(Overlay::Command(CommandLine::new(Tab::Transport)));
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
        if self.app.selected_transport().is_none() {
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

    /// `:sheet` writes the sheet of the right pane.
    fn tab_command(&mut self, command: LineCommand, _args: &str) {
        if command == LineCommand::Sheet {
            self.write_sheet();
        }
    }

    fn command_error(&mut self, text: String) {
        self.app.status.error = Some(text);
    }
}
