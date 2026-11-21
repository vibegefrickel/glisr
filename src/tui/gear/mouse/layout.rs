//! The screen areas of the last draw and the hit test on them.

use ratatui::layout::{Position, Rect};

use crate::tui::gear::app::Pane;

/// The layout is empty until the first draw.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct ScreenLayout {
    pub(crate) screen: Rect,
    /// The whole panes, for the wheel. In the maximal layout, the areas inside the boxes.
    pub(crate) lists: Rect,
    pub(crate) content: Rect,
    /// The entry index and the rows of each visible entry of the left pane.
    pub(crate) entries: Vec<(usize, Rect)>,
    /// The line index and the row of each visible line of the right pane.
    pub(crate) lines: Vec<(usize, Rect)>,
}

impl ScreenLayout {
    /// The pane under `position`.
    pub(super) const fn pane(&self, position: Position) -> Option<Pane> {
        if self.lists.contains(position) {
            Some(Pane::Lists)
        } else if self.content.contains(position) {
            Some(Pane::Content)
        } else {
            None
        }
    }

    /// The entry index of the left pane under `position`.
    pub(super) fn entry(&self, position: Position) -> Option<usize> {
        hit(&self.entries, position)
    }

    /// The line index of the right pane under `position`.
    pub(super) fn line(&self, position: Position) -> Option<usize> {
        hit(&self.lines, position)
    }
}

/// The index of the area under `position`.
fn hit(areas: &[(usize, Rect)], position: Position) -> Option<usize> {
    areas
        .iter()
        .find(|(_, rect)| rect.contains(position))
        .map(|(index, _)| *index)
}
