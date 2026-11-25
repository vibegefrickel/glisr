//! The mouse: the wheel scrolls the pane under the pointer without a change of the focus, and a
//! click selects a place or moves the focus to the weather pane. The draw stores the screen
//! areas of the last frame, so a position maps to a target.

mod layout;
#[cfg(test)]
mod tests;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::Position;

pub(crate) use layout::ScreenLayout;

use crate::tui::weather::{
    app::{App, Command},
    keys::Action,
};

#[derive(Debug, Default, Clone)]
pub(crate) struct MouseState {
    pub(crate) layout: ScreenLayout,
}

impl App {
    /// A mouse event does what the keys do. A dialog takes keys only, so the mouse does nothing
    /// while it is open and cannot select another place under it.
    pub(crate) fn mouse(&mut self, event: MouseEvent) -> Option<Command> {
        if self.in_dialog() {
            return None;
        }
        self.status.clear();
        let position = Position::new(event.column, event.row);
        // After a resize, the old areas are stale until the next draw.
        if !self.mouse.layout.screen.contains(position) {
            return None;
        }
        match event.kind {
            MouseEventKind::ScrollDown => self.wheel(position, Action::Down),
            MouseEventKind::ScrollUp => self.wheel(position, Action::Up),
            MouseEventKind::Down(MouseButton::Left) => self.click(position),
            _ => None,
        }
    }

    /// The wheel works on the pane under it and leaves the focus where it is.
    fn wheel(&mut self, position: Position, action: Action) -> Option<Command> {
        if self.waits_for_a_key() {
            return None;
        }
        let pane = self.mouse.layout.pane(position)?;
        let focus = std::mem::replace(&mut self.pane, pane);
        let command = self.apply(action);
        self.pane = focus;
        command
    }

    /// A click selects and focuses. While the help waits, a click closes it. While the filter
    /// waits, a click keeps the filter.
    fn click(&mut self, position: Position) -> Option<Command> {
        if self.waits_for_a_key() {
            return self.apply(Action::Back);
        }
        if self.filtering() {
            self.filter_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
            return None;
        }
        // The entries come from the last draw. A remove in the same read can make the list
        // shorter, so the entry must still exist.
        if let Some(index) = self
            .mouse
            .layout
            .entry(position)
            .filter(|&index| index < self.order.len())
        {
            self.focus_places();
            self.select_place(index);
        } else if let Some(pane) = self.mouse.layout.pane(position) {
            self.pane = pane;
        }
        None
    }
}
