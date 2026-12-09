//! The session of the Routes tab: the app state, the key map and the store. After each event,
//! the session starts a task, one at a time, that loads the shapes of the tracks of the selected
//! adventure, one time each. The task sends the shapes as a `Msg`, so the loop never parses a GPX
//! file. After a draw that missed the map picture, a second task draws it (`map`). The import of
//! `:import` runs its network steps in tasks too (`import`), and so do the question and the merge
//! of `:merge` (`edit`) and the sheet of `:sheet` (`sheet`). `:kind` and `:split` still read their
//! GPX file in the loop.

mod areas;
mod command;
mod edit;
mod editor;
mod forecast;
mod import;
mod map;
mod picker;
mod places;
mod pois;
mod shapes;
mod sheet;
#[cfg(test)]
mod tests;

pub(crate) use map::MapTiles;
pub(crate) use picker::FilePicker;

use std::{path::PathBuf, sync::Arc};

use crossterm::event::{
    Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEventKind,
};
use jiff::tz::TimeZone;
use ratatui::layout::Position;
use tokio::sync::mpsc;
use tuilibr::text_field::{
    Edit as TextEdit, edit_for_key,
    editor::{Edited, edit_text},
};

use crate::{
    areas::{AreaSites, overpass::Interpreter},
    config::{Config, PoisConfig},
    geo::search,
    map::{fetch::Blocked, layer::Sources},
    model::{Adventure, AdventureId, TrackKind},
    msg::Msg,
    store::Store,
    tui::{
        links::{Navigate, weather_request},
        routes::app::{App, Command},
        session::{mouse_acts, mouse_drags},
        web::{self, OpenUrl},
    },
};

/// The app state plus what the tab needs to load the tracks.
pub(crate) struct Session {
    store: Store,
    tx: mpsc::UnboundedSender<Msg>,
    pub(crate) app: App,
    /// The servers and the cache of the map tiles.
    tiles: MapTiles,
    /// `gp`, `gw` and `gt` ask the loop for another tab. The loop takes the request after the key.
    navigation: Option<Navigate>,
    /// Opens a URL in the browser. The tests put a function here that opens no browser.
    open_url: OpenUrl,
    /// Ctrl-G in a text field asks for the editor. The loop opens it after the key.
    editor_pending: bool,
    /// Edits a text in the editor of the user. The tests put a function here that starts no
    /// editor.
    pub(super) edit_text: fn(&str, bool) -> Edited,
    /// The file picker of `:import`: `None` opens the prompt of the path.
    file_picker: Option<FilePicker>,
    /// Runs the file picker. The tests put a function here that starts no picker.
    pub(super) pick_files: fn(&FilePicker, &std::path::Path) -> Result<Vec<PathBuf>, String>,
    /// The import of `:import` between its steps.
    import: Option<import::Pending>,
    /// The web services of the import.
    import_sites: import::ImportSites,
    /// The zone of the days of a tracked track: the zone of the system.
    zone: TimeZone,
    /// The services of the protected areas. A test points them at the test server, or turns
    /// the fetch off with `None`.
    area_sites: Option<AreaSites>,
    /// The Overpass interpreter of the POIs. A test points it at the test server, or turns the
    /// fetch off with `None`.
    poi_site: Option<Interpreter>,
    /// The forecast API of the Forecast box. A test points it at the test server, or turns the
    /// fetch off with `None`.
    pub(super) forecast_site: Option<String>,
    /// The categories and the corridor of the POIs, from the config.
    pois_config: PoisConfig,
    /// The place search of Open-Meteo for `ob`. A test points it at the test server.
    place_site: String,
    /// The adventures that a removal or a merge took away since the last change of the tab.
    /// The loop hands them to the Transport tab, so a link to a reused id cannot match.
    pub(crate) removed: Vec<AdventureId>,
    /// `true` after the Packing list box or `t` changes a list. The loop then loads the library
    /// of the Gear tab again.
    pub(crate) gear_stale: bool,
    /// The directory of the sheets of `:sheet`.
    pub(super) sheets_dir: PathBuf,
    /// Opens a written sheet in the browser. A test opens nothing.
    pub(super) open_sheet: fn(&std::path::Path) -> std::io::Result<()>,
    /// A task writes a sheet now. A second `:sheet` waits for it, so the tile servers get no
    /// burst.
    writing_sheet: bool,
    /// The offline file of the OSM data. `None` reads no file, as in the tests.
    pub(super) offline: Option<crate::offline::Source>,
    /// Reads the shapes of an adventure in the task of `follow_selection`. A test puts a
    /// function here that panics.
    pub(super) read_shapes: fn(&Store, AdventureId, &[TrackKind]) -> crate::tracks::shape::Shapes,
}

impl Session {
    /// The tab starts with the adventures of the store and the shapes of the first one.
    /// `tiles_dir` is the tile cache, and `sheets_dir` takes the sheets of `:sheet`.
    pub(crate) fn new(
        config: &Config,
        store: Store,
        adventures: Vec<Adventure>,
        tx: mpsc::UnboundedSender<Msg>,
        (tiles_dir, sheets_dir): (PathBuf, PathBuf),
    ) -> Self {
        let mut session = Self {
            store,
            tx,
            app: App::new(adventures, config.layout),
            tiles: MapTiles {
                sources: Sources::default(),
                dir: tiles_dir,
                cap: config.map.cache_bytes(),
                look: config.map.look(),
                blocked: Blocked::default(),
                client: Arc::default(),
                trimmer: Arc::default(),
            },
            navigation: None,
            open_url: web::open_in_browser,
            editor_pending: false,
            edit_text: |text, multi_line| edit_text(text, multi_line),
            file_picker: None,
            pick_files: picker::pick_files,
            import: None,
            import_sites: import::ImportSites::default(),
            zone: TimeZone::system(),
            area_sites: Some(AreaSites::default()),
            poi_site: Some(Interpreter::default()),
            forecast_site: Some(crate::meteo::forecast::BASE_URL.to_owned()),
            pois_config: config.pois.clone(),
            place_site: search::BASE_URL.to_owned(),
            removed: Vec::new(),
            gear_stale: false,
            sheets_dir,
            open_sheet: crate::sheet::open,
            writing_sheet: false,
            offline: None,
            read_shapes: shapes::read_shapes,
        };
        session.app.home = std::env::home_dir();
        session
            .app
            .brouter_profile
            .clone_from(&config.routes.brouter_profile);
        session.follow_selection();
        session
    }

    /// Gives the offline file to the fetches and the import. `None` takes it away.
    pub(super) fn use_offline(&mut self, source: Option<crate::offline::Source>) {
        self.import_sites.offline.clone_from(&source);
        // shortcut: the dates stay until the next start, read them again when an update can run
        // inside the TUI.
        self.app.offline_dates = source
            .as_ref()
            .map_or_default(crate::offline::Source::dates);
        self.offline = source;
    }

    /// `true` while the filter, the help, a merge, the picker or a dialog takes the keys, so
    /// `H` and `L` stay in the tab.
    pub(crate) fn takes_letters(&self) -> bool {
        self.app.filtering()
            || self.app.waits_for_a_key()
            || self.app.merging()
            || self.app.picking()
            || self.app.in_dialog()
    }

    /// `true` once after Ctrl-G in a text field, so the loop lends the terminal to the editor.
    pub(crate) const fn take_editor_pending(&mut self) -> bool {
        std::mem::replace(&mut self.editor_pending, false)
    }

    /// The request of the last key for another tab, one time.
    pub(crate) const fn take_navigation(&mut self) -> Option<Navigate> {
        self.navigation.take()
    }

    /// `gr` of the Gear tab: selects the adventure and loads its shapes.
    pub(crate) fn open_adventure(&mut self, id: AdventureId) {
        self.app.open_adventure(id);
        self.follow_selection();
        // `open_adventure` closes every dialog, also the question of a running import.
        self.offer_question();
    }

    /// The tab goes away: a pending first key of a pair drops.
    pub(crate) const fn left_tab(&mut self) {
        self.app.keys.reset();
    }

    /// When the user quits, the result is `true`.
    pub(crate) fn on_event(&mut self, event: &Event) -> bool {
        let quit = self.handle(event);
        self.follow_selection();
        self.offer_question();
        quit
    }

    fn handle(&mut self, event: &Event) -> bool {
        // A click or the wheel drops the first key of a pair.
        if let Event::Mouse(mouse) = event
            && mouse_acts(mouse.kind)
        {
            self.app.keys.reset();
        }
        // A click on the map beside an open picker closes the picker, a prompt or a question,
        // as Esc does.
        if let Event::Mouse(mouse) = event
            && mouse.kind == MouseEventKind::Down(MouseButton::Left)
            && (self.app.picking() || self.app.in_dialog())
        {
            let position = Position::new(mouse.column, mouse.row);
            let in_picker = self
                .app
                .mouse
                .layout
                .picker
                .is_some_and(|picker| picker.contains(position));
            if self.app.on_map(position) && !in_picker {
                let esc = KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE);
                return self.handle(&Event::Key(esc));
            }
        }
        let key = match event {
            Event::Key(key) => key,
            // A pointer move carries no action and keeps the text on the screen. The picker and
            // a dialog keep the list under them still.
            Event::Mouse(mouse)
                if (mouse_acts(mouse.kind) || mouse_drags(mouse.kind))
                    && !self.app.picking()
                    && !self.app.in_dialog() =>
            {
                self.app.mouse(*mouse);
                return false;
            }
            _ => return false,
        };
        if key.kind == KeyEventKind::Release {
            return false;
        }
        // `Ctrl-c` quits in every mode, in the filter input too.
        if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
            return true;
        }
        self.app.status.clear();
        // Ctrl-G in a text field opens the editor after this key.
        if edit_for_key(key) == Some(TextEdit::OpenEditor) && self.app.editor_text().is_some() {
            self.editor_pending = true;
            return false;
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
        // The picker of the Packing list box or of the places of `ob` takes every key: the
        // letters go into its filter.
        if self.app.picking() {
            let command = self.app.picker_key(key);
            return self.run(command);
        }
        // A prompt or a question takes every key, so its letters never reach the key map.
        if self.app.in_dialog() {
            let command = self.app.dialog_key(key);
            return self.run(command);
        }
        // The question of a merge takes `y`, `o` and Esc, and keeps every other key out.
        if self.app.merge_asks() {
            let command = self.app.merge_key(key);
            return self.run(command);
        }
        let inside = self.app.inside_box();
        let popup = self.app.popup_shows();
        let Some(action) = self.app.keys.action(*key, inside, popup) else {
            return false;
        };
        let command = self.app.apply(action);
        self.run(command)
    }

    /// Runs the work that the app asked for. When the user quits, the result is `true`.
    fn run(&mut self, command: Option<Command>) -> bool {
        match command {
            Some(Command::Quit) => return true,
            Some(Command::MergeOverlap { from, into }) => self.merge_overlap(from, into),
            Some(Command::Merge { from, into, keep }) => self.merge(from, into, keep),
            Some(Command::SetLayer { id, layer }) => self.set_layer(id, layer),
            Some(Command::SetList { id, list }) => self.set_list(id, list),
            Some(Command::OpenList(list)) => self.navigation = Some(Navigate::Gear(list)),
            Some(Command::OpenWeather(id)) => {
                let today = self.app.today();
                self.navigation = self
                    .app
                    .adventure_by_id(id)
                    .and_then(|adventure| weather_request(adventure, today));
            }
            Some(Command::OpenTransport(id)) => self.navigation = Some(Navigate::Transport(id)),
            Some(Command::SearchPlace(query)) => self.start_place_search(query),
            Some(Command::Edit(edit)) => self.edit(&edit),
            Some(Command::Open(url)) => self.open(&url),
            Some(Command::Import { id, kind, file }) => self.start_import(id, kind, file),
            Some(Command::ImportAnswer(yes)) => self.import_answer(yes),
            Some(Command::Fetch { id, kind }) => self.fetch_along(id, kind),
            None => {}
        }
        false
    }

    /// Loads the adventures again at a tab change, because another tab can change them in the
    /// store: a list removal clears a packing list. An error keeps the old adventures.
    pub(super) fn reload_adventures(&mut self) {
        match self.store.adventures() {
            Ok(adventures) => self.app.reloaded(adventures),
            Err(error) => {
                tracing::warn!(error = %error, "load the adventures again");
                self.app.status.error = Some(format!("The adventures do not load: {error:#}"));
            }
        }
    }

    /// Keeps the shapes of a task, also for an adventure that the user left. When the message
    /// changes nothing on the screen, the result is `false`.
    pub(crate) fn on_message(&mut self, message: Msg) -> bool {
        let (id, shapes) = match message {
            Msg::ShapesLoaded { id, shapes } => (id, shapes),
            Msg::ImportLoaded(result) => return self.import_loaded(result),
            Msg::ImportDrafted(result) => return self.import_drafted(result),
            Msg::AreasFetched {
                id,
                kind,
                stamp,
                result,
            } => return self.areas_fetched(id, kind, &stamp, result),
            Msg::PoisFetched {
                id,
                kind,
                stamp,
                result,
            } => return self.pois_fetched(id, kind, &stamp, result),
            Msg::RouteForecastFetched { id, stamp, result } => {
                return self.forecast_fetched(id, stamp, result);
            }
            Msg::PlacesFound { query, result } => return self.app.places_found(&query, result),
            Msg::SheetWritten(result) => return self.sheet_written(result),
            Msg::MergeOverlapRead { from, into, result } => {
                return self.overlap_read(from, into, result);
            }
            Msg::Merged {
                from,
                into,
                names,
                result,
            } => return self.merged((from, into), names, result),
            _ => return false,
        };
        // A merge changed the tracks while the task ran, so the result is old.
        if self.app.stale.remove(&id) {
            self.app.loading.remove(&id);
            self.follow_selection();
            return true;
        }
        let selected = self
            .app
            .selected()
            .is_some_and(|adventure| adventure.id == id);
        for kind in [TrackKind::Planned, TrackKind::Tracked] {
            if let Some(error) = shapes.error(kind) {
                tracing::warn!(error, id = id.0, "load a track");
                if selected {
                    self.app.status.error =
                        Some(format!("The {} track does not load: {error}", kind.key()));
                }
            }
        }
        self.app.store_shapes(id, shapes);
        // A late result can push the selected adventure out of the cache.
        self.follow_selection();
        true
    }
}
