//! The session of the Routes tab: the app state, the key map and the store. After each event,
//! the session starts a task, one at a time, that loads the shapes of the tracks of the selected
//! adventure, one time each. The task sends the shapes as a `Msg`, so the loop never parses a GPX file. After
//! a draw that missed the map picture, a second task draws it (`map`). The import of `i` runs
//! its network steps in tasks too (`import`).

mod areas;
mod edit;
mod editor;
mod import;
mod map;
mod places;
mod pois;
#[cfg(test)]
mod tests;

pub(crate) use map::MapTiles;

use std::path::PathBuf;

use anyhow::Result;
use crossterm::event::{Event, KeyCode, KeyEventKind, KeyModifiers};
use jiff::tz::TimeZone;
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
    model::{Adventure, AdventureId, KeepPlanned, ListId, MapLayer, TrackKind},
    msg::Msg,
    store::Store,
    tracks::{
        file, merge,
        shape::{Shape, Shapes},
    },
    tui::{
        links::{Navigate, weather_request},
        routes::{
            app::{App, Command},
            keys::KeyMap,
        },
        session::mouse_acts,
        web::{self, OpenUrl},
    },
};

/// The app state plus what the tab needs to load the tracks.
pub(crate) struct Session {
    store: Store,
    tx: mpsc::UnboundedSender<Msg>,
    pub(crate) app: App,
    keys: KeyMap,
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
    edit_text: fn(&str, bool) -> Edited,
    /// The import of `i` between its steps.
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
    /// The categories and the corridor of the POIs, from the config.
    pois_config: PoisConfig,
    /// The place search of Open-Meteo for `ob`. A test points it at the test server.
    place_site: String,
}

impl Session {
    /// The tab starts with the adventures of the store and the shapes of the first one.
    /// `tiles_dir` is the tile cache.
    pub(crate) fn new(
        config: &Config,
        store: Store,
        adventures: Vec<Adventure>,
        tx: mpsc::UnboundedSender<Msg>,
        tiles_dir: PathBuf,
    ) -> Self {
        let mut session = Self {
            store,
            tx,
            app: App::new(adventures, config.layout),
            keys: KeyMap::default(),
            tiles: MapTiles {
                sources: Sources::default(),
                dir: tiles_dir,
                cap: config.map.cache_bytes(),
                look: config.map.look(),
                blocked: Blocked::default(),
            },
            navigation: None,
            open_url: web::open_in_browser,
            editor_pending: false,
            edit_text: |text, multi_line| edit_text(text, multi_line),
            import: None,
            import_sites: import::ImportSites::default(),
            zone: TimeZone::system(),
            area_sites: Some(AreaSites::default()),
            poi_site: Some(Interpreter::default()),
            pois_config: config.pois.clone(),
            place_site: search::BASE_URL.to_owned(),
        };
        session.app.home = std::env::home_dir();
        session
            .app
            .brouter_profile
            .clone_from(&config.routes.brouter_profile);
        session.follow_selection();
        session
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
    pub(crate) fn left_tab(&mut self) {
        self.keys.reset();
    }

    /// When the user quits, the result is `true`.
    pub(crate) fn on_event(&mut self, event: &Event) -> bool {
        let quit = self.handle(event);
        self.follow_selection();
        self.offer_question();
        quit
    }

    fn handle(&mut self, event: &Event) -> bool {
        let key = match event {
            Event::Key(key) => key,
            // A pointer move carries no action and keeps the text on the screen. The picker and
            // a dialog keep the list under them still.
            Event::Mouse(mouse)
                if mouse_acts(mouse.kind) && !self.app.picking() && !self.app.in_dialog() =>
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
            self.app.overlay = None;
            return false;
        }
        // The picker of `p` or of the places of `ob` takes every key: the letters go into its
        // filter.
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
        let Some(action) = self.keys.action(*key) else {
            return false;
        };
        let command = self.app.apply(action);
        self.run(command)
    }

    /// Runs the work that the app asked for. When the user quits, the result is `true`.
    fn run(&mut self, command: Option<Command>) -> bool {
        match command {
            Some(Command::Quit) => return true,
            Some(Command::Merge { from, into, keep }) => self.merge(from, into, keep),
            Some(Command::SetLayer { id, layer }) => self.set_layer(id, layer),
            Some(Command::SetList { id, list }) => self.set_list(id, list),
            Some(Command::OpenList(list)) => self.navigation = Some(Navigate::Gear(list)),
            Some(Command::OpenWeather(id)) => {
                self.navigation = self.app.adventure_by_id(id).and_then(weather_request);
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

    /// `gm`: stores the next layer, then loads the adventures again. An error shows in the
    /// message row and changes nothing.
    fn set_layer(&mut self, id: AdventureId, layer: MapLayer) {
        let stored = self
            .store
            .set_map_layer(id, layer)
            .and_then(|()| self.store.adventures());
        match stored {
            Ok(adventures) => self.app.layer_stored(adventures, id),
            Err(error) => {
                tracing::warn!(error = %error, "store the map layer");
                self.app.status.error = Some(format!("The map layer does not change: {error:#}"));
            }
        }
    }

    /// `p`: stores the packing list, then loads the adventures again. An error shows in the
    /// message row and changes nothing.
    fn set_list(&mut self, id: AdventureId, list: Option<ListId>) {
        let stored = self
            .store
            .set_packing_list(id, list)
            .and_then(|()| self.store.adventures());
        match stored {
            Ok(adventures) => self.app.list_stored(adventures, id),
            Err(error) => {
                tracing::warn!(error = %error, "store the packing list");
                self.app.status.error =
                    Some(format!("The packing list does not change: {error:#}"));
            }
        }
    }

    /// Reads the trips of the store again, after an edit that moved or removed some. An error
    /// keeps the old trips, and the next change of the tab loads them again.
    pub(super) fn reload_trips(&mut self) {
        match self.store.trips() {
            Ok(trips) => self.app.trips = trips,
            Err(error) => tracing::warn!(error = %error, "load the trips"),
        }
    }

    /// The same merge as `glisr route merge`. The adventures load again from the store and the
    /// cursor goes to `into`. An error shows in the message row and changes nothing.
    fn merge(&mut self, from: AdventureId, into: AdventureId, keep: KeepPlanned) {
        let (Some(source), Some(target)) = (
            self.app.adventure_by_id(from).cloned(),
            self.app.adventure_by_id(into).cloned(),
        ) else {
            return;
        };
        if let Err(error) = merge::merge(&self.store, &source, &target, keep, &self.zone) {
            tracing::warn!(error = %error, "merge adventures");
            self.app.status.error = Some(format!("The merge failed: {error:#}"));
            return;
        }
        self.adventure_gone(from);
        // The merge moved the trips of `from`, so the rows of the gone id must not stay.
        self.reload_trips();
        // The tracks of both adventures changed, so their map draws again.
        self.app.map.shown = None;
        self.app.map.failed = None;
        // The store has merged. A reload error must not say that the merge failed.
        match self.store.adventures() {
            Ok(adventures) => {
                self.app.merged(adventures, from, into);
                self.app.status.text =
                    format!("merged \"{}\" into \"{}\"", source.name, target.name);
            }
            Err(error) => {
                tracing::warn!(error = %error, "load the adventures after a merge");
                self.app.overlay = None;
                self.app.status.error =
                    Some(format!("Merged, but the list does not load: {error:#}"));
            }
        }
    }

    /// Follows the selected adventure after each change: the view of `Tab` goes back to "both"
    /// for another adventure, and the load of its shapes starts, if the app has none and no
    /// task loads them. The task sends `Msg::ShapesLoaded`. With the shapes, a track without
    /// areas or without POIs starts their fetch.
    fn follow_selection(&mut self) {
        self.app.follow_selection();
        let Some(adventure) = self.app.selected() else {
            return;
        };
        let id = adventure.id;
        if self.app.shapes.contains_key(&id) {
            self.app.touch_shapes(id);
            self.follow_areas();
            self.follow_pois();
            return;
        }
        // One task at a time, so a held `j` parses only the adventure that the user reaches.
        // The end of the task starts the load of the selected adventure.
        if !self.app.loading.is_empty() {
            return;
        }
        let kinds: Vec<TrackKind> = adventure.tracks.iter().map(|track| track.kind).collect();
        if kinds.is_empty() {
            self.app.store_shapes(id, Shapes::default());
            return;
        }
        self.app.loading.insert(id);
        let store = self.store.clone();
        let tx = self.tx.clone();
        tokio::task::spawn_blocking(move || {
            let shapes = read_shapes(&store, id, &kinds);
            if tx.send(Msg::ShapesLoaded { id, shapes }).is_err() {
                tracing::debug!(id = id.0, "the loop ended before the shapes arrived");
            }
        });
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
            Msg::PlacesFound { query, result } => return self.app.places_found(&query, result),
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

/// Reads and parses the GPX files of one adventure. A track that does not load keeps its error.
fn read_shapes(store: &Store, id: AdventureId, kinds: &[TrackKind]) -> Shapes {
    let mut shapes = Shapes::default();
    for &kind in kinds {
        shapes.set(
            kind,
            shape(store, id, kind).map_err(|error| format!("{error:#}")),
        );
    }
    shapes
}

/// The shape of one track from its GPX file in the store.
fn shape(store: &Store, id: AdventureId, kind: TrackKind) -> Result<Option<Shape>> {
    let Some(bytes) = store.track_file(id, kind)? else {
        return Ok(None);
    };
    let gpx = file::read(&bytes)?;
    Ok(Some(Shape::of(&file::segments(&gpx))))
}
