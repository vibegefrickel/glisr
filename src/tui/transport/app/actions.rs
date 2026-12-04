//! The meaning of the keys and of the clicks of the Transport tab: the cursor over the search and
//! the transports, the cursor over the results, the panes and the scroll that follows the cursor.

use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::Position;

use crate::{
    model::Direction,
    tui::transport::{
        app::{App, Command, Overlay, Pane},
        keys::Action,
    },
};

impl App {
    /// Gives the action its meaning.
    pub(crate) fn apply(&mut self, action: Action) -> Option<Command> {
        match action {
            Action::Quit => return Some(Command::Quit),
            Action::Help => self.overlay = Some(Overlay::Help),
            Action::ToggleLayout => self.panes.toggle_layout(),
            Action::ToggleList => {
                self.panes.toggle_list();
                if !self.panes.list_shown() {
                    self.pane = Pane::Detail;
                }
            }
            Action::NextPane => match self.pane {
                Pane::List => self.pane = Pane::Detail,
                Pane::Detail => self.focus_list(),
            },
            Action::Right => self.pane = Pane::Detail,
            Action::Left | Action::Back => self.focus_list(),
            Action::Enter => return self.enter(),
            Action::Down => self.move_cursor(1),
            Action::Up => self.move_cursor(-1),
            Action::First => self.move_list(isize::MIN),
            Action::Last => self.move_list(isize::MAX),
            Action::EditSearch => self.focus_search(),
            Action::Save => return self.save_result(),
            Action::Remove => self.remove_key(),
            Action::SearchBack => self.back_key(),
            Action::Attach => return self.attach_key(),
            Action::OpenRoutes => return self.open_routes(),
            Action::OpenList => return self.open_list(),
            Action::OpenBahn => return Some(self.open_bahn()),
            Action::OpenLde => {
                return Some(Command::Open(
                    crate::transit::booking::LDE_PLANNER.to_owned(),
                ));
            }
        }
        None
    }

    /// Enter on the search gives it the keys, on a transport the focus goes to the right pane,
    /// and on a result it saves the result.
    fn enter(&mut self) -> Option<Command> {
        match self.pane {
            Pane::List if self.on_search() => self.focus_search(),
            Pane::List => self.pane = Pane::Detail,
            Pane::Detail if self.shown_results().is_some() => return self.save_result(),
            Pane::Detail => {}
        }
        None
    }

    /// `h` and Esc: the list shows and takes the focus.
    const fn focus_list(&mut self) {
        self.pane = Pane::List;
        self.panes.show_list();
    }

    /// In the list, `j` and `k` move the cursor. In the right pane, they move over the results
    /// or select the box of a way.
    fn move_cursor(&mut self, step: isize) {
        match self.pane {
            Pane::List => self.move_list(step),
            Pane::Detail if self.on_search() => self.move_result(step),
            Pane::Detail => self.move_way(step),
        }
    }

    /// Moves the cursor of the list by `step` entries: the search, then the transports.
    fn move_list(&mut self, step: isize) {
        self.cursor = self
            .cursor
            .saturating_add_signed(step)
            .min(self.order.len());
        self.way = Direction::Outbound;
        self.keep_cursor_visible();
    }

    /// Moves the scroll so the two rows of the selected transport show. The search always
    /// shows.
    pub(crate) const fn keep_cursor_visible(&mut self) {
        let Some(index) = self.cursor.checked_sub(1) else {
            self.scroll = 0;
            return;
        };
        let first = index * 2;
        if first < self.scroll {
            self.scroll = first;
        } else if first + 2 > self.scroll + self.rows {
            self.scroll = (first + 2).saturating_sub(self.rows);
        }
    }

    /// A click selects the search, a transport or a result, and the wheel moves the cursor of
    /// the pane under the mouse.
    pub(crate) fn mouse(&mut self, mouse: MouseEvent) {
        let at = Position::new(mouse.column, mouse.row);
        match mouse.kind {
            MouseEventKind::Down(MouseButton::Left) => self.click(at),
            MouseEventKind::ScrollDown if self.layout.list.contains(at) => self.move_list(1),
            MouseEventKind::ScrollUp if self.layout.list.contains(at) => self.move_list(-1),
            MouseEventKind::ScrollDown if self.layout.detail.contains(at) => self.move_result(1),
            MouseEventKind::ScrollUp if self.layout.detail.contains(at) => self.move_result(-1),
            _ => {}
        }
    }

    /// A click on the search, a transport or a result selects it, with the focus on its pane.
    fn click(&mut self, at: Position) {
        if self.layout.search.contains(at) {
            self.cursor = 0;
            self.pane = Pane::List;
        } else if let Some(&(cursor, _)) = self
            .layout
            .entries
            .iter()
            .find(|(_, area)| area.contains(at))
        {
            self.cursor = cursor;
            self.way = Direction::Outbound;
            self.pane = Pane::List;
        } else if let Some(&(index, _)) = self
            .layout
            .results
            .iter()
            .find(|(_, area)| area.contains(at))
        {
            if let Some(results) = &mut self.results {
                results.cursor = index;
            }
            self.pane = Pane::Detail;
        } else if self.layout.detail.contains(at) {
            self.pane = Pane::Detail;
        }
    }
}
