//! The state of the tile map: the spec of the picture in the store, the spec that a task draws,
//! the spec that failed, and the spec that the last draw wanted. A spec changes with the
//! adventure, the layer, the view, the size of the box, the zoom and the centre, so each change
//! draws a new picture. A scroll and a drag inside the margin move only the crop.
//!
//! A picture that failed, and a picture with gaps of tiles that did not load, load again after
//! `RETRY`. The loop draws at each full minute, so a network that returns fills the map.

use std::time::{Duration, Instant};

use crate::{
    map::MapSpec,
    model::{Adventure, AdventureId},
    tui::routes::app::{App, Command},
};

/// The wait before a failed picture or a picture with gaps loads again. One try a minute asks
/// the servers only for the tiles of the box on the screen.
pub(crate) const RETRY: Duration = Duration::from_secs(60);

/// The wait after an overlay of the BfN that did not load, before the map asks for it again.
pub(crate) const OVERLAY_PAUSE: Duration = Duration::from_mins(10);

/// A picture that did not come: its spec, the error and the time.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Failed {
    pub(crate) spec: MapSpec,
    pub(crate) error: String,
    pub(crate) at: Instant,
}

#[derive(Debug, Default)]
pub(crate) struct MapState {
    /// The spec of the map picture in the store.
    pub(crate) shown: Option<MapSpec>,
    /// The time when the shown picture came with gaps. `None` for a whole picture.
    pub(crate) gaps_at: Option<Instant>,
    /// The spec of the picture that a task draws now. One task runs at a time.
    pub(crate) loading: Option<MapSpec>,
    /// The task of `loading` started before the tracks changed, so its picture is old. The
    /// session drops it and starts no second task before it ends.
    pub(crate) stale: bool,
    /// The last picture that did not come. Without a shown picture, the map shows the braille
    /// dots and the error.
    pub(crate) failed: Option<Failed>,
    /// The spec that the last draw showed or wanted.
    pub(crate) wanted: Option<MapSpec>,
    /// The time when the overlay of the BfN did not load. The map leaves it out for
    /// `OVERLAY_PAUSE`.
    pub(crate) overlay_failed_at: Option<Instant>,
}

impl MapState {
    /// The tracks of the adventure changed: the next picture draws again. A task that runs
    /// keeps its place, and the session drops its result, so one task runs at a time.
    pub(crate) fn reset(&mut self) {
        self.shown = None;
        self.stale = self.loading.is_some();
    }

    /// The spec of the next task at `now`: the wanted spec, while no task runs. A whole picture
    /// in the store needs no task. A failed picture and a picture with gaps wait for `RETRY`.
    pub(crate) fn next_load(&self, now: Instant) -> Option<&MapSpec> {
        let wanted = self.wanted.as_ref()?;
        if self.loading.is_some() {
            return None;
        }
        let waits = |at: Instant| now.saturating_duration_since(at) < RETRY;
        if self
            .failed
            .as_ref()
            .is_some_and(|failed| &failed.spec == wanted && waits(failed.at))
        {
            return None;
        }
        if self.shown.as_ref() == Some(wanted) && self.gaps_at.is_none_or(waits) {
            return None;
        }
        Some(wanted)
    }

    /// A task ended at `now`. `Ok` gives the number of the tiles that did not load, and means
    /// that the session put the picture of `spec` into the store. After an error, an older
    /// picture of the same spec stays.
    pub(crate) fn rendered(&mut self, spec: MapSpec, result: Result<usize, String>, now: Instant) {
        if self.loading.as_ref() == Some(&spec) {
            self.loading = None;
        }
        match result {
            Ok(missing) => {
                if self.error_of(&spec).is_some() {
                    self.failed = None;
                }
                self.shown = Some(spec);
                self.gaps_at = (missing > 0).then_some(now);
            }
            Err(error) => {
                self.failed = Some(Failed {
                    spec,
                    error,
                    at: now,
                });
            }
        }
    }

    /// The overlay of the BfN did not load at `now`, so the next pictures leave it out.
    pub(crate) const fn overlay_failed(&mut self, now: Instant) {
        self.overlay_failed_at = Some(now);
    }

    /// `true` while the overlay waits after a failure at `now`.
    pub(crate) fn overlay_waits(&self, now: Instant) -> bool {
        self.overlay_failed_at
            .is_some_and(|at| now.saturating_duration_since(at) < OVERLAY_PAUSE)
    }

    /// The error of `spec`, if its last picture did not come.
    pub(crate) fn error_of(&self, spec: &MapSpec) -> Option<&str> {
        self.failed
            .as_ref()
            .filter(|failed| &failed.spec == spec)
            .map(|failed| failed.error.as_str())
    }
}

impl App {
    /// `zm`: asks the session to store the next layer of the selected adventure.
    pub(crate) fn next_layer(&self) -> Option<Command> {
        let adventure = self.selected()?;
        Some(Command::SetLayer {
            id: adventure.id,
            layer: adventure.map_layer.next(),
        })
    }

    /// The store keeps the new layer of `id`. The adventures load again, and the cursor stays.
    pub(crate) fn layer_stored(&mut self, adventures: Vec<Adventure>, id: AdventureId) {
        self.reloaded(adventures);
        if let Some(layer) = self
            .adventure_by_id(id)
            .map(|adventure| adventure.map_layer)
        {
            self.status.text = format!("map: {}", layer.name());
            self.map_view.cap(layer.max_zoom());
        }
    }
}
