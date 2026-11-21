//! The session of the Weather tab: the app state plus the work that it starts. The fetch and the
//! browser run from here, and the messages of the tasks come back here.

mod commands;
mod fetch;
mod lookup;
mod messages;
#[cfg(test)]
pub(crate) mod tests;

use crossterm::event::{Event, KeyCode, KeyEventKind, KeyModifiers};
use tokio::{sync::mpsc, task::JoinHandle};

use crate::{
    config::Config,
    geo,
    meteo::{cache, forecast::BASE_URL},
    model::Place,
    msg::Msg,
    paths::Paths,
    store::Store,
    tui::{
        session::mouse_acts,
        weather::{
            app::{App, Command},
            keys::KeyMap,
        },
    },
};

/// The app state plus what the tab needs to start work.
pub(crate) struct Session {
    paths: Paths,
    store: Store,
    /// The length of the forecast in days, from the config.
    forecast_days: i64,
    tx: mpsc::UnboundedSender<Msg>,
    pub(crate) app: App,
    keys: KeyMap,
    /// The running fetch of all places.
    fetch: Option<JoinHandle<()>>,
    /// The text of the fetch error on the message row, so the next good fetch can clear it.
    fetch_error: Option<String>,
    /// The base URL of the forecast API. A test points it at a local server.
    site: String,
    /// The base URLs of the place search and of the reverse lookup, for the same reason.
    search_site: String,
    reverse_site: String,
    /// The program behind `o`. A test points it at a script.
    open_program: String,
}

impl Session {
    /// The app shows the cache of each place at once. A cache that does not parse is left out,
    /// and the fetch writes it again.
    pub(crate) fn new(
        config: &Config,
        paths: Paths,
        store: Store,
        places: Vec<Place>,
        tx: mpsc::UnboundedSender<Msg>,
    ) -> Self {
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
            forecast_days: config.forecast_days,
            tx,
            app,
            keys: KeyMap::default(),
            fetch: None,
            fetch_error: None,
            site: BASE_URL.to_owned(),
            search_site: geo::search::BASE_URL.to_owned(),
            reverse_site: geo::reverse::BASE_URL.to_owned(),
            open_program: "open".to_owned(),
        }
    }

    /// `true` while a text input, a dialog or the help takes the keys, so `H` and `L` stay in
    /// the tab.
    pub(crate) fn takes_letters(&self) -> bool {
        self.app.filtering() || self.app.in_dialog() || self.app.waits_for_a_key()
    }

    /// When the user quits, the result is `true`.
    pub(crate) fn on_event(&mut self, event: &Event) -> bool {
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
        let Some(action) = self.keys.action(*key) else {
            return false;
        };
        let command = self.app.apply(action);
        self.run(command)
    }
}
