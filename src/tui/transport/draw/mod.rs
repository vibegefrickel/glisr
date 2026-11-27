//! The screen of the Transport tab: the list of the adventures, the two boxes of the trips of the
//! selected adventure, and the status bar and the message row at the bottom.

mod list;
mod status;
#[cfg(test)]
mod tests;
mod trips;

use ratatui::{
    Frame,
    buffer::Buffer,
    layout::{Constraint, Layout, Rect},
};

use crate::tui::{
    clock::Clock,
    command, frame,
    picker::{PickerView, draw_picker},
    tabs::{Tab, TabBar},
    transport::{
        app::{ADVENTURE_PICKER_TITLE, App, Mode, Overlay, Pane},
        help,
    },
};

/// The list pane and the trips pane, and the boxes of the maximal layout.
struct Panes {
    list: Rect,
    trips: Rect,
    list_box: Option<Rect>,
}

/// One frame. The scroll and the mouse depend on the terminal size, so the draw stores the
/// visible rows and the screen areas in the app.
pub(crate) fn draw(frame: &mut Frame<'_>, app: &mut App, clock: &Clock, tabs: &mut TabBar) {
    let [main, bar, message] = Layout::vertical([
        Constraint::Min(0),
        Constraint::Length(1),
        Constraint::Length(1),
    ])
    .areas(frame.area());
    let panes = draw_panes(frame.buffer_mut(), app, main);
    app.layout.adventures = panes.list;
    app.layout.trips = panes.trips;
    let group_rule = list::draw_list(frame, app, panes.list);
    trips::draw_trips(frame, app, panes.trips);
    let inactive = match app.pane {
        Pane::Adventures => panes.trips,
        Pane::Trips => panes.list,
    };
    frame::dim_pane(frame.buffer_mut(), Some(inactive));
    if let (Some(list_box), Some(y)) = (panes.list_box, group_rule) {
        frame::join_rule(
            frame.buffer_mut(),
            list_box,
            y,
            app.pane == Pane::Adventures,
        );
    }
    status::draw_bar(frame, app, bar, clock, tabs);
    status::draw_message(frame, app, message);
    if let Some(picker) = app.picker() {
        let choices = app.picker_choices(picker);
        let title = app.picker_title(picker);
        let view = PickerView {
            title: &title,
            filter: &picker.filter,
            cursor: picker.cursor,
            choices: &choices,
        };
        draw_picker(frame, &view, panes.trips);
    } else if let Some(picker) = app.adventure_picker() {
        let choices = app.adventure_choices(picker);
        let view = PickerView {
            title: ADVENTURE_PICKER_TITLE,
            filter: &picker.filter,
            cursor: picker.cursor,
            choices: &choices,
        };
        draw_picker(frame, &view, panes.trips);
    }
    if app.overlay == Some(Overlay::Commands) {
        command::help::draw(frame, command::of(Tab::Transport));
    } else if app.mode() == Mode::Help {
        help::draw(frame);
    }
}

/// Splits `area` into the two panes and draws their frame: the line of the minimal layout or the
/// titled boxes of the maximal layout. A hidden list has no area.
fn draw_panes(buffer: &mut Buffer, app: &App, area: Rect) -> Panes {
    let list_shown = app.panes.list_shown();
    if app.panes.layout() == frame::Layout::Minimal {
        let (list, split, trips) = frame::split(area, list_shown);
        frame::divider(buffer, split);
        return Panes {
            list,
            trips,
            list_box: None,
        };
    }
    let (list_box, trips_box) = frame::split_boxed(area, list_shown);
    let list_active = app.pane == Pane::Adventures;
    let trips = frame::pane_box(buffer, trips_box, "Trips", !list_active);
    let list = frame::pane_box(buffer, list_box, "Adventures", list_active);
    Panes {
        list,
        trips,
        list_box: Some(list_box),
    }
}
