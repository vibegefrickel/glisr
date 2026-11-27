//! The cache of the shapes of the tracks of the last adventures that the user selected.

use crate::{model::AdventureId, tracks::shape::Shapes, tui::routes::app::App};

/// The adventures whose shapes stay in memory. The cache drops the oldest one after that.
pub(crate) const SHAPE_CACHE: usize = 8;

impl App {
    /// Keeps the shapes of an adventure and drops the oldest ones above `SHAPE_CACHE`.
    pub(crate) fn store_shapes(&mut self, id: AdventureId, shapes: Shapes) {
        self.loading.remove(&id);
        self.shape_order.retain(|known| *known != id);
        self.shape_order.push_back(id);
        self.shapes.insert(id, shapes);
        while self.shape_order.len() > SHAPE_CACHE {
            if let Some(oldest) = self.shape_order.pop_front() {
                self.shapes.remove(&oldest);
            }
        }
    }

    /// Drops the shapes of an adventure whose tracks changed. A task that still loads them has
    /// an old result, so the adventure becomes stale. The new tracks ask for their areas and
    /// their POIs.
    pub(crate) fn drop_shapes(&mut self, id: AdventureId) {
        self.shapes.remove(&id);
        self.shape_order.retain(|known| *known != id);
        self.areas.forget(id);
        self.pois.forget(id);
        if self.loading.contains(&id) {
            self.stale.insert(id);
        }
    }

    /// Marks the shapes of a selected adventure as the newest, so the cache drops the adventure
    /// that the user left longest ago.
    pub(crate) fn touch_shapes(&mut self, id: AdventureId) {
        if let Some(position) = self.shape_order.iter().position(|known| *known == id) {
            self.shape_order.remove(position);
            self.shape_order.push_back(id);
        }
    }
}
