//! The mouse of the Routes tab: the wheel scrolls the pane under the pointer without a change of
//! the focus, and a click selects an adventure or focuses a box of the details. Over the tile
//! map, Ctrl and the wheel zoom and a left drag pans (`app::zoom`). The draw stores the screen
//! areas of the last frame, so a position maps to a target.

use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::{Position, Rect};

use crate::tui::routes::{
    app::{App, DetailBox, Pane},
    keys::Action,
};

/// The screen areas of the last draw. The layout is empty until the first draw.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct ScreenLayout {
    pub(crate) screen: Rect,
    /// The whole panes, for the wheel. In the maximal layout, the areas inside the boxes.
    pub(crate) adventures: Rect,
    pub(crate) details: Rect,
    /// The list index and the rows of each visible entry.
    pub(crate) entries: Vec<(usize, Rect)>,
    /// The cells of each box of the details that shows.
    pub(crate) boxes: Vec<(DetailBox, Rect)>,
    /// The box of an open picker, with its frame.
    pub(crate) picker: Option<Rect>,
}

impl ScreenLayout {
    /// The pane under `position`.
    const fn pane(&self, position: Position) -> Option<Pane> {
        if self.adventures.contains(position) {
            Some(Pane::Adventures)
        } else if self.details.contains(position) {
            Some(Pane::Details)
        } else {
            None
        }
    }

    /// The box of the details under `position`.
    fn detail_box(&self, position: Position) -> Option<DetailBox> {
        self.boxes
            .iter()
            .find(|(_, rect)| rect.contains(position))
            .map(|(target, _)| *target)
    }

    /// The list index of the entry under `position`.
    fn entry(&self, position: Position) -> Option<usize> {
        self.entries
            .iter()
            .find(|(_, rect)| rect.contains(position))
            .map(|(index, _)| *index)
    }
}

#[derive(Debug, Default, Clone)]
pub(crate) struct MouseState {
    pub(crate) layout: ScreenLayout,
}

impl App {
    /// A mouse event does what the keys do. While the help waits, a click closes it. While the
    /// filter or the question of a merge waits, the mouse does nothing.
    pub(crate) fn mouse(&mut self, event: MouseEvent) {
        if self.filtering() || self.merge_asks() {
            return;
        }
        self.status.clear();
        let position = Position::new(event.column, event.row);
        // After a resize, the old areas are stale until the next draw.
        if !self.mouse.layout.screen.contains(position) {
            return;
        }
        if self.waits_for_a_key() {
            if event.kind == MouseEventKind::Down(MouseButton::Left) {
                self.overlay = None;
            }
            return;
        }
        if self.map_mouse(event) {
            return;
        }
        match event.kind {
            MouseEventKind::ScrollDown => self.wheel(position, Action::Down),
            MouseEventKind::ScrollUp => self.wheel(position, Action::Up),
            MouseEventKind::Down(MouseButton::Left) => self.click(position),
            _ => {}
        }
    }

    /// The wheel works on the pane under it and leaves the focus where it is.
    fn wheel(&mut self, position: Position, action: Action) {
        let Some(pane) = self.mouse.layout.pane(position) else {
            return;
        };
        // The pick of a merge moves the cursor of the list only.
        if self.merging() && pane != Pane::Adventures {
            return;
        }
        // The wheel scrolls the column of the boxes and leaves the focus of the details.
        if pane == Pane::Details {
            let last = self.detail_lines.saturating_sub(self.detail_rows);
            self.detail_scroll = if action == Action::Down {
                (self.detail_scroll + 1).min(last)
            } else {
                self.detail_scroll.saturating_sub(1)
            };
            return;
        }
        let focus = std::mem::replace(&mut self.pane, pane);
        self.apply(action);
        self.pane = focus;
    }

    /// A click on an entry selects it. A click in the details gives them the focus, and a click
    /// on a box focuses the box.
    fn click(&mut self, position: Position) {
        // The entries come from the last draw, so the entry must still exist.
        if let Some(index) = self
            .mouse
            .layout
            .entry(position)
            .filter(|&index| index < self.order.len())
        {
            self.focus_adventures();
            self.select(index);
        } else if let Some(pane) = self.mouse.layout.pane(position).filter(|_| !self.merging()) {
            // The pick of a merge keeps the focus on the list.
            if pane == Pane::Adventures {
                // As `h` does, so the next `l` does not land inside the box again.
                self.focus_adventures();
            } else {
                self.pane = pane;
            }
            if let Some(target) = self.mouse.layout.detail_box(position) {
                self.focus(target);
                // The box under the pointer shows already, so the column keeps its scroll.
                self.detail_follow = false;
            }
        }
    }
}
