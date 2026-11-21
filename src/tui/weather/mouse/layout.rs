//! The screen areas of the last draw and the hit test on them.

use ratatui::layout::{Position, Rect};

use crate::tui::weather::app::Pane;

/// The layout is empty until the first draw.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct ScreenLayout {
    pub(crate) screen: Rect,
    /// The whole panes, for the wheel. In the maximal layout, the areas inside the boxes.
    pub(crate) places: Rect,
    pub(crate) weather: Rect,
    /// The list index and the rows of each visible place entry.
    pub(crate) entries: Vec<(usize, Rect)>,
}

impl ScreenLayout {
    /// The pane under `position`.
    pub(super) const fn pane(&self, position: Position) -> Option<Pane> {
        if self.places.contains(position) {
            Some(Pane::Places)
        } else if self.weather.contains(position) {
            Some(Pane::Weather)
        } else {
            None
        }
    }

    /// The list index of the place entry under `position`.
    pub(super) fn entry(&self, position: Position) -> Option<usize> {
        self.entries
            .iter()
            .find(|(_, rect)| rect.contains(position))
            .map(|(index, _)| *index)
    }
}
