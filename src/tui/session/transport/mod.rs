//! The session of the Transport tab: the keys, the search of `f` in a task, and the writes of the
//! trips through the store, one transaction each. The trips load again after each write.

#[cfg(test)]
mod tests;

use std::time::Duration;

use crossterm::event::{Event, KeyCode, KeyEventKind, KeyModifiers};
use jiff::tz::TimeZone;
use tokio::sync::mpsc;

use crate::{
    config::Config,
    http,
    model::{Adventure, AdventureId, Direction, Place, TripDraft},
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

/// The app state plus what the tab needs for the search and the writes.
pub(crate) struct Session {
    store: Store,
    tx: mpsc::UnboundedSender<Msg>,
    pub(crate) app: App,
    keys: KeyMap,
    /// `gr` asks the loop for the Routes tab. The loop takes the request after the key.
    navigation: Option<Navigate>,
    /// Opens a URL in the browser. The tests put a function here that opens no browser.
    open_url: OpenUrl,
    /// The server of Transitous. A test points it at its test server.
    site: String,
}

impl Session {
    /// The tab starts with the adventures and the trips of the store.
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
        };
        session.reload_trips();
        session
    }

    /// `true` while a prompt, a question, the picker or the help takes the keys.
    pub(crate) const fn takes_letters(&self) -> bool {
        self.app.takes_letters()
    }

    /// The request of the last key for another tab, one time.
    pub(crate) const fn take_navigation(&mut self) -> Option<Navigate> {
        self.navigation.take()
    }

    /// `gt` of the Routes tab: selects the adventure, with the focus on the list. An adventure
    /// without transport starts the flow of `a`.
    pub(crate) fn open_adventure(&mut self, id: AdventureId) {
        self.app.open_adventure(id);
    }

    /// The tab goes away: a pending first key of a pair drops.
    pub(crate) fn left_tab(&mut self) {
        self.keys.reset();
    }

    /// Another tab shows: the adventure without transport of `a` or `gt` drops from the list.
    pub(crate) fn leave(&mut self) {
        self.app.release_pending();
    }

    /// Takes the adventures of the Routes tab, the places of the Weather tab and the packing
    /// lists of the Gear tab. The trips load again, because the Routes tab can remove an
    /// adventure with its trips.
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
            // A click closes the help, and the waiting results of a search can open then.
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
        // `Ctrl-c` quits in every mode, in a prompt too.
        if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
            return true;
        }
        self.app.status.clear();
        let command = if self.app.mode() == Mode::Help {
            self.app.overlay = None;
            None
        } else if self.app.mode() == Mode::Pick {
            self.app.pick_key(key)
        } else if self.app.takes_letters() {
            self.app.dialog_key(key)
        } else {
            let Some(action) = self.keys.action(*key) else {
                return false;
            };
            self.app.apply(action)
        };
        let quit = self.run(command);
        // A question or the help that closed lets the waiting results of a search open.
        self.app.open_ready();
        quit
    }

    /// Runs the work that the app asked for. When the user quits, the result is `true`.
    fn run(&mut self, command: Option<Command>) -> bool {
        match command {
            Some(Command::Quit) => return true,
            Some(Command::Search(search)) => self.start_search(*search),
            Some(Command::Save(id, draft)) => self.save(id, &draft),
            Some(Command::Remove(id, direction)) => self.remove(id, direction),
            Some(Command::Open(url)) => match web::open(self.open_url, &url) {
                Ok(text) => self.app.status.text = text,
                Err(error) => self.app.status.error = Some(error),
            },
            Some(Command::Navigate(request)) => self.navigation = Some(request),
            None => {}
        }
        false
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

    /// Takes the answer of the running search. An answer of another search changes nothing.
    pub(crate) fn on_message(&mut self, message: Msg) -> bool {
        let Msg::TripsFound { search, result } = message else {
            return false;
        };
        if self.app.searching.as_ref() != Some(&*search) {
            return false;
        }
        self.app.found(*search, result);
        true
    }

    /// Enter in the picker: stores the trip, then loads the trips again.
    fn save(&mut self, id: AdventureId, draft: &TripDraft) {
        match self.store.save_trip(id, draft) {
            Ok(()) => {
                self.app.status.text = format!("stored the {} trip", draft.direction.key());
                self.reload_trips();
            }
            Err(error) => self.app.status.error = Some(format!("{error:#}")),
        }
    }

    /// `y` after `x`: removes the trip, then loads the trips again.
    fn remove(&mut self, id: AdventureId, direction: Direction) {
        match self.store.remove_trip(id, direction) {
            Ok(()) => {
                self.app.status.text = format!("removed the {} trip", direction.key());
                self.reload_trips();
            }
            Err(error) => self.app.status.error = Some(format!("{error:#}")),
        }
    }

    /// Reads the trips of the store. An error keeps the old trips and shows in the message row.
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

    /// The waiting results of a search open after the command, as after a question.
    fn after_command(&mut self) {
        self.app.open_ready();
    }

    fn show_commands(&mut self) {
        self.app.overlay = Some(Overlay::Commands);
    }

    /// `x`: the trip of the box of the selected adventure.
    fn delete(&mut self, ask: bool) {
        self.app.status.clear();
        let command = self.app.apply(Action::Remove);
        let silent = self.app.status.text.is_empty() && self.app.status.error.is_none();
        if command.is_none() && self.app.overlay.is_none() && silent {
            NOTHING_SELECTED.clone_into(&mut self.app.status.text);
        } else {
            self.run(command);
            if !ask && self.app.mode() == Mode::Confirm {
                let command = self.app.dialog_key(&yes());
                self.run(command);
            }
        }
    }

    fn command_error(&mut self, text: String) {
        self.app.status.error = Some(text);
    }
}
