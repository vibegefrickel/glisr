//! The session of the Routes tab: the app state, the key map and the store. After each event,
//! the session loads the shapes of the tracks of the selected adventure, one time each, so the
//! map and the profile have their points.

#[cfg(test)]
mod tests;

use anyhow::Result;
use crossterm::event::{Event, KeyCode, KeyEventKind, KeyModifiers};

use crate::{
    config::Config,
    model::{Adventure, AdventureId, TrackKind},
    store::Store,
    tracks::{file, shape::Shape},
    tui::{
        routes::{
            app::{App, Command, Shapes},
            keys::KeyMap,
        },
        session::mouse_acts,
    },
};

/// The app state plus what the tab needs to load the tracks.
pub(crate) struct Session {
    store: Store,
    pub(crate) app: App,
    keys: KeyMap,
}

impl Session {
    /// The tab starts with the adventures of the store and the shapes of the first one.
    pub(crate) fn new(config: &Config, store: Store, adventures: Vec<Adventure>) -> Self {
        let mut session = Self {
            store,
            app: App::new(adventures, config.layout),
            keys: KeyMap::default(),
        };
        session.load_shapes();
        session
    }

    /// `true` while the filter or the help takes the keys, so `H` and `L` stay in the tab.
    pub(crate) fn takes_letters(&self) -> bool {
        self.app.filtering() || self.app.waits_for_a_key()
    }

    /// The tab goes away: a pending first key of a pair drops.
    pub(crate) fn left_tab(&mut self) {
        self.keys.reset();
    }

    /// When the user quits, the result is `true`.
    pub(crate) fn on_event(&mut self, event: &Event) -> bool {
        let quit = self.handle(event);
        self.load_shapes();
        quit
    }

    fn handle(&mut self, event: &Event) -> bool {
        let key = match event {
            Event::Key(key) => key,
            // A pointer move carries no action and keeps the text on the screen.
            Event::Mouse(mouse) if mouse_acts(mouse.kind) => {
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
        let Some(action) = self.keys.action(*key) else {
            return false;
        };
        self.app.apply(action) == Some(Command::Quit)
    }

    /// Loads the shapes of the selected adventure, if the app has none yet. A track that does
    /// not load shows its error, and the app does not ask again.
    fn load_shapes(&mut self) {
        let Some(adventure) = self.app.selected() else {
            return;
        };
        let id = adventure.id;
        if self.app.shapes.contains_key(&id) {
            return;
        }
        let kinds: Vec<TrackKind> = adventure.tracks.iter().map(|track| track.kind).collect();
        let mut shapes = Shapes::default();
        for kind in kinds {
            match self.shape(id, kind) {
                Ok(shape) => match kind {
                    TrackKind::Planned => shapes.planned = shape,
                    TrackKind::Tracked => shapes.tracked = shape,
                },
                Err(error) => {
                    tracing::warn!(error = format!("{error:#}"), id = id.0, "load a track");
                    self.app.status.error =
                        Some(format!("The {} track does not load: {error:#}", kind.key()));
                }
            }
        }
        self.app.shapes.insert(id, shapes);
    }

    /// The shape of one track from its GPX file in the store.
    fn shape(&self, id: AdventureId, kind: TrackKind) -> Result<Option<Shape>> {
        let Some(bytes) = self.store.track_file(id, kind)? else {
            return Ok(None);
        };
        let gpx = file::read(&bytes)?;
        Ok(Some(Shape::of(&file::segments(&gpx))))
    }
}
