//! The session of the Weather tab: the app state plus the work that it starts. The fetch and the
//! browser run from here, and the messages of the tasks come back here.

mod commands;
mod fetch;
mod lookup;
mod messages;
#[cfg(test)]
pub(crate) mod tests;

use std::collections::HashSet;

use crossterm::event::{Event, KeyCode, KeyEventKind, KeyModifiers};
use jiff::{Timestamp, civil::Date};
use tokio::{sync::mpsc, task::JoinHandle};

use crate::{
    config::Config,
    geo,
    meteo::{cache, forecast::BASE_URL},
    model::{Place, PlaceId},
    msg::Msg,
    paths::Paths,
    store::Store,
    tui::{
        command::{Command as LineCommand, CommandLine},
        session::{
            command::{CommandTab, NOTHING_SELECTED, yes},
            mouse_acts,
        },
        tabs::Tab,
        weather::{
            app::{App, Command, Overlay},
            keys::Action,
        },
    },
};

/// The app state plus what the tab needs to start work.
pub(crate) struct Session {
    paths: Paths,
    store: Store,
    /// The ids of the places that the session read from the store or wrote last. A place in the
    /// store outside this set comes from another process, and a save keeps it.
    known: HashSet<PlaceId>,
    /// The length of the forecast in days, from the config.
    forecast_days: i64,
    tx: mpsc::UnboundedSender<Msg>,
    pub(crate) app: App,
    /// The running fetch of all places.
    fetch: Option<JoinHandle<()>>,
    /// The number of the last fetch of all places, so the end of an older fetch changes nothing.
    fetches: u64,
    /// The text of the fetch error on the message row, so the next good fetch can clear it.
    fetch_error: Option<String>,
    /// The base URL of the forecast API. A test points it at a local server.
    pub(super) site: String,
    /// The base URLs of the place search and of the reverse lookup, for the same reason.
    search_site: String,
    pub(super) reverse_site: String,
    /// The offline file for the name of a place. `None` reads no file, as in the tests.
    pub(super) offline: Option<crate::offline::Source>,
    /// Opens the URL of `oo` in the browser. The tests put a function here that opens no
    /// browser.
    pub(super) open_url: crate::tui::web::OpenUrl,
    /// Opens a written sheet in the viewer. A test opens nothing.
    pub(super) open_sheet: fn(&std::path::Path) -> std::io::Result<()>,
}

impl Session {
    /// `:sheet`: writes the sheet of the forecast of the selected place and opens it.
    fn write_sheet(&mut self) {
        let Some(place) = self.app.selected_place() else {
            self.app.status.error =
                Some("No place is selected: :sheet writes its forecast.".into());
            return;
        };
        let written = crate::sheet::write_weather(
            place,
            self.app.forecast(place),
            Timestamp::now(),
            &self.paths.sheets_dir(),
        )
        .map_err(|error| format!("{error:#}"));
        let status = &mut self.app.status;
        crate::tui::session::editor::open_sheet(
            self.open_sheet,
            written,
            (&mut status.text, &mut status.error),
        );
    }

    /// The app shows the cache of each place at once. It skips a cache that does not parse, and
    /// the fetch writes it again.
    pub(crate) fn new(
        config: &Config,
        paths: Paths,
        store: Store,
        places: Vec<Place>,
        tx: mpsc::UnboundedSender<Msg>,
    ) -> Self {
        let known = places.iter().map(Place::id).collect();
        let mut app = App::new(places, config.layout);
        for place in &app.places {
            let id = place.id();
            match cache::read(&paths, &id) {
                Ok(Some(forecast)) => {
                    app.forecasts.insert(id, forecast);
                }
                Ok(None) => {}
                Err(error) => tracing::warn!(error = format!("{error:#}"), %id, "read the cache"),
            }
        }
        Self {
            paths,
            store,
            known,
            forecast_days: config.forecast_days,
            tx,
            app,
            fetch: None,
            fetches: 0,
            fetch_error: None,
            site: BASE_URL.to_owned(),
            search_site: geo::search::BASE_URL.to_owned(),
            reverse_site: geo::reverse::BASE_URL.to_owned(),
            offline: None,
            open_url: crate::tui::web::open_in_browser,
            open_sheet: crate::sheet::open,
        }
    }

    /// `true` while a text input, a dialog or the help takes the keys, so `H` and `L` stay in
    /// the tab.
    pub(crate) fn takes_letters(&self) -> bool {
        self.app.filtering() || self.app.in_dialog() || self.app.waits_for_a_key()
    }

    /// `gw` of the Routes tab: selects the place or adds it. A new place goes to the store and
    /// gets its forecast at once.
    pub(crate) fn open_place(&mut self, place: &Place, day: Option<Date>) {
        let command = self.app.open_place(place, day, Timestamp::now());
        self.run(command);
    }

    /// The tab goes away: a pending first key of a pair drops.
    pub(crate) const fn left_tab(&mut self) {
        self.app.keys.reset();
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
            // A pointer move carries no action and keeps the text on the screen.
            Event::Mouse(mouse) if mouse_acts(mouse.kind) => {
                let command = self.app.mouse(*mouse);
                return self.run(command);
            }
            _ => return false,
        };
        if key.kind == KeyEventKind::Release {
            return false;
        }
        // `Ctrl-c` quits in every mode, in the filter input too.
        if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
            return self.run(Some(Command::Quit));
        }
        self.app.status.clear();
        // A dialog takes the letters too, for the text and for the answer `y`.
        if self.app.in_dialog() {
            let command = self.app.dialog_key(*key);
            return self.run(command);
        }
        // The filter input takes the letters, so `q` and `j` go into the text.
        if self.app.filtering() {
            self.app.filter_key(*key);
            return false;
        }
        // The help takes the next key, also a key that the key map does not know.
        if self.app.waits_for_a_key() {
            self.app.help_key(key);
            return false;
        }
        let Some(action) = self.app.keys.action(*key) else {
            return false;
        };
        let command = self.app.apply(action);
        self.run(command)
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
        self.app.overlay = Some(Overlay::Command(CommandLine::new(Tab::Weather)));
        true
    }

    fn close_command_line(&mut self) {
        self.app.overlay = None;
    }

    fn show_commands(&mut self) {
        self.app.overlay = Some(Overlay::Commands);
    }

    fn delete(&mut self, ask: bool) {
        self.app.status.clear();
        let command = self.app.apply(Action::Remove);
        if command.is_none() && self.app.overlay.is_none() {
            NOTHING_SELECTED.clone_into(&mut self.app.status.text);
            return;
        }
        self.run(command);
        if !ask && self.app.in_dialog() {
            let command = self.app.dialog_key(yes());
            self.run(command);
        }
    }

    fn reload(&mut self) {
        self.app.status.clear();
        let command = self.app.apply(Action::Refresh);
        self.run(command);
    }

    /// `:sheet` writes the sheet of the forecast of the selected place.
    fn tab_command(&mut self, command: LineCommand, _args: &str) {
        if command == LineCommand::Sheet {
            self.write_sheet();
        }
    }

    fn command_error(&mut self, text: String) {
        self.app.status.error = Some(text);
    }
}
