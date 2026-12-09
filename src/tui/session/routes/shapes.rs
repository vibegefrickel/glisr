//! The load of the shapes of the tracks of the selected adventure. A task reads and parses the
//! GPX files outside the loop, one task at a time, and sends `Msg::ShapesLoaded`.

use anyhow::Result;

use crate::{
    model::{AdventureId, TrackKind},
    msg::Msg,
    store::Store,
    tracks::{
        file,
        shape::{Shape, Shapes},
    },
    tui::session::{routes::Session, task},
};

impl Session {
    /// Follows the selected adventure after each change: the map of another adventure shows
    /// its whole track, and the load of its shapes starts, if the app has none and no
    /// task loads them. The task sends `Msg::ShapesLoaded`. With the shapes, a track without
    /// areas or without POIs starts their fetch. The forecast needs no shape.
    pub(crate) fn follow_selection(&mut self) {
        self.app.follow_selection();
        self.follow_forecast();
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
        let read = self.read_shapes;
        tokio::spawn(async move {
            let read_kinds = kinds.clone();
            let result = task::blocking(move || Ok::<_, String>(read(&store, id, &read_kinds)));
            // A panic of the read gives each track the error, so the loading mark clears.
            let shapes = result.await.unwrap_or_else(|error| {
                let mut shapes = Shapes::default();
                for &kind in &kinds {
                    shapes.set(kind, Err(error.clone()));
                }
                shapes
            });
            if tx.send(Msg::ShapesLoaded { id, shapes }).is_err() {
                tracing::debug!(id = id.0, "the loop ended before the shapes arrived");
            }
        });
    }
}

/// Reads and parses the GPX files of one adventure. A track that does not load keeps its error.
pub(super) fn read_shapes(store: &Store, id: AdventureId, kinds: &[TrackKind]) -> Shapes {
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
