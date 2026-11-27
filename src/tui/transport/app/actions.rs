//! The meaning of the keys and of the clicks of the Transport tab: the cursor, the boxes, the
//! panes and the scroll that follows the cursor.

use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::Position;

use crate::{
    model::Direction,
    tui::{
        links::Navigate,
        transport::{
            app::{App, Command, Overlay, Pane},
            keys::Action,
        },
    },
};

impl App {
    /// Gives the action its meaning. A cursor that leaves the pending adventure drops it.
    pub(crate) fn apply(&mut self, action: Action) -> Option<Command> {
        let command = self.act(action);
        self.follow_cursor();
        command
    }

    /// The meaning of each action.
    fn act(&mut self, action: Action) -> Option<Command> {
        match action {
            Action::Quit => return Some(Command::Quit),
            Action::Help => self.overlay = Some(Overlay::Help),
            Action::ToggleLayout => self.panes.toggle_layout(),
            Action::ToggleList => {
                self.panes.toggle_list();
                if !self.panes.list_shown() {
                    self.pane = Pane::Trips;
                }
            }
            Action::NextBox => self.direction = self.direction.other(),
            Action::Right | Action::Enter => self.pane = Pane::Trips,
            Action::Left => self.focus_list(),
            Action::Back => {
                self.focus_list();
                self.release_pending();
            }
            Action::Down => self.move_cursor(1),
            Action::Up => self.move_cursor(-1),
            Action::First => self.cursor = 0,
            Action::Last => self.cursor = self.order.len().saturating_sub(1),
            Action::Search => return self.search_key(),
            Action::Remove => self.remove_key(),
            Action::Add => self.add_key(),
            Action::OpenRoutes => {
                return self
                    .selected()
                    .map(|adventure| Command::Navigate(Navigate::Routes(adventure.id)));
            }
            Action::OpenList => return self.open_list(),
            Action::OpenBahn => return self.open_bahn(),
            Action::OpenLde => {
                return Some(Command::Open(
                    crate::transit::booking::LDE_PLANNER.to_owned(),
                ));
            }
        }
        None
    }

    /// `h` and Esc: the list shows and takes the focus.
    const fn focus_list(&mut self) {
        self.pane = Pane::Adventures;
        self.panes.show_list();
    }

    /// In the list, `j` and `k` move the cursor. In the boxes, they change the box.
    fn move_cursor(&mut self, step: isize) {
        match self.pane {
            Pane::Adventures => {
                let last = self.order.len().saturating_sub(1);
                self.cursor = self.cursor.saturating_add_signed(step).min(last);
            }
            Pane::Trips => {
                self.direction = if step > 0 {
                    Direction::Return
                } else {
                    Direction::Outbound
                };
            }
        }
    }

    /// Moves the scroll so the two rows of the selected entry show.
    pub(crate) const fn keep_cursor_visible(&mut self) {
        let first = self.entry_line(self.cursor);
        if first < self.scroll {
            self.scroll = first.saturating_sub(1);
        } else if first + 2 > self.scroll + self.rows {
            self.scroll = (first + 2).saturating_sub(self.rows);
        }
    }

    /// The first line of the entry `index`: the planned group has a heading, the done group a
    /// rule and a heading.
    pub(crate) const fn entry_line(&self, index: usize) -> usize {
        if index < self.planned {
            1 + index * 2
        } else {
            3 + index * 2
        }
    }

    /// A click selects an entry or a box, and the wheel moves the cursor of the list.
    pub(crate) fn mouse(&mut self, mouse: MouseEvent) {
        let at = Position::new(mouse.column, mouse.row);
        match mouse.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                if let Some(&(index, _)) = self
                    .layout
                    .entries
                    .iter()
                    .find(|(_, area)| area.contains(at))
                {
                    self.cursor = index;
                    self.pane = Pane::Adventures;
                } else if let Some(&(direction, _)) =
                    self.layout.boxes.iter().find(|(_, area)| area.contains(at))
                {
                    self.direction = direction;
                    self.pane = Pane::Trips;
                }
            }
            MouseEventKind::ScrollDown if self.layout.adventures.contains(at) => self.move_list(1),
            MouseEventKind::ScrollUp if self.layout.adventures.contains(at) => self.move_list(-1),
            _ => {}
        }
        self.follow_cursor();
    }

    fn move_list(&mut self, step: isize) {
        let last = self.order.len().saturating_sub(1);
        self.cursor = self.cursor.saturating_add_signed(step).min(last);
    }

    /// `gp`: the packing list of the selected adventure in the Gear tab. Without a list, a
    /// message shows.
    fn open_list(&mut self) -> Option<Command> {
        let adventure = self.selected()?;
        let Some(list) = self.packing_list(adventure).map(|list| list.id) else {
            "No packing list. p in Routes links one.".clone_into(&mut self.status.text);
            return None;
        };
        Some(Command::Navigate(Navigate::Gear(list)))
    }
}
