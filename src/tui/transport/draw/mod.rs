//! The screen of the Transport tab: the search and the saved transports on the left, the
//! results or the legs of the selected transport on the right, and the status bar and the
//! message row at the bottom.

mod detail;
mod list;
mod status;
#[cfg(test)]
mod tests;

use ratatui::{
    Frame,
    buffer::Buffer,
    layout::{Constraint, Layout, Rect},
    style::Color,
};
use tuilibr::icons::{Icon, IconPicture, Look};

use crate::tui::{
    clock::Clock,
    command, frame,
    picker::{PickerView, draw_picker},
    pictures::{PictureCache, PictureKey},
    tabs::{Tab, TabBar},
    transport::{
        app::{ADVENTURE_PICKER_TITLE, App, Overlay, PLACE_PICKER_TITLE, Pane, STOP_PICKER_TITLE},
        format::Mainly,
        help,
    },
};

/// The icon of `mainly`, the kind of transport that takes the most time of a trip.
fn mainly_icon(pictures: &mut PictureCache, mainly: Mainly) -> IconPicture<'_, PictureKey> {
    let (icon, color) = match mainly {
        Mainly::Rail => (Icon::Train, Color::Red),
        Mainly::Bus => (Icon::Bus, Color::Magenta),
        Mainly::Walk => (Icon::PersonSimpleWalk, Color::LightGreen),
        Mainly::Mixed => (Icon::Path, Color::Blue),
    };
    pictures.icon(icon, Look::badge(color))
}

/// The list pane and the right pane, and their boxes in the maximal layout.
struct Panes {
    list: Rect,
    detail: Rect,
    list_box: Option<Rect>,
    detail_box: Option<Rect>,
}

/// One frame. The scroll and the mouse depend on the terminal size, so the draw stores the
/// visible rows and the screen areas in the app.
pub(crate) fn draw(
    frame: &mut Frame<'_>,
    app: &mut App,
    pictures: &mut PictureCache,
    clock: &Clock,
    tabs: &mut TabBar,
) {
    let [main, bar, message] = Layout::vertical([
        Constraint::Min(0),
        Constraint::Length(1),
        Constraint::Length(1),
    ])
    .areas(frame.area());
    let panes = draw_panes(frame.buffer_mut(), app, main);
    app.layout.list = panes.list;
    app.layout.detail = panes.detail;
    let search_rule = list::draw_list(frame, app, pictures, panes.list);
    let header_rule = detail::draw_detail(frame, app, pictures, panes.detail);
    let inactive = match app.pane {
        Pane::List => panes.detail,
        Pane::Detail => panes.list,
    };
    frame::dim_pane(frame.buffer_mut(), Some(inactive));
    if let (Some(list_box), Some(y)) = (panes.list_box, search_rule) {
        frame::join_rule(frame.buffer_mut(), list_box, y, app.pane == Pane::List);
    }
    if let (Some(detail_box), Some(y)) = (panes.detail_box, header_rule) {
        frame::join_rule(frame.buffer_mut(), detail_box, y, app.pane == Pane::Detail);
    }
    status::draw_bar(frame, app, bar, clock, tabs);
    status::draw_message(frame, app, message);
    if let Some(picker) = app.place_picker() {
        let choices = App::place_choices(picker);
        let view = PickerView {
            title: if picker.stops {
                STOP_PICKER_TITLE
            } else {
                PLACE_PICKER_TITLE
            },
            filter: &picker.filter,
            cursor: picker.cursor,
            choices: &choices,
        };
        draw_picker(frame, &view, panes.detail);
    } else if let Some(picker) = app.adventure_picker() {
        let choices = app.adventure_choices(picker);
        let view = PickerView {
            title: ADVENTURE_PICKER_TITLE,
            filter: &picker.filter,
            cursor: picker.cursor,
            choices: &choices,
        };
        draw_picker(frame, &view, panes.detail);
    }
    match app.overlay {
        Some(Overlay::Commands) => command::help::draw(frame, command::of(Tab::Transport)),
        Some(Overlay::Sources) => help::draw_sources(frame),
        Some(Overlay::Help) => help::draw(frame),
        _ => {}
    }
}

/// Splits `area` into the two panes and draws their frame: the line of the minimal layout or the
/// titled boxes of the maximal layout. A hidden list has no area.
fn draw_panes(buffer: &mut Buffer, app: &App, area: Rect) -> Panes {
    let list_shown = app.panes.list_shown();
    if app.panes.layout() == frame::Layout::Minimal {
        let (list, split, detail) = frame::split(area, list_shown);
        frame::divider(buffer, split);
        return Panes {
            list,
            detail,
            list_box: None,
            detail_box: None,
        };
    }
    let (list_box, detail_box) = frame::split_boxed(area, list_shown);
    let list_active = app.pane == Pane::List;
    let title = if app.selected_transport().is_some() {
        "Transport"
    } else {
        "Results"
    };
    let detail = frame::pane_box(buffer, detail_box, title, !list_active);
    let list = frame::pane_box(buffer, list_box, "Transports", list_active);
    Panes {
        list,
        detail,
        list_box: Some(list_box),
        detail_box: Some(detail_box),
    }
}
