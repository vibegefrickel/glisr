//! The screen: the left pane with the closet and the lists, the right pane with the content of
//! the selected entry, and the status bar and the message row at the bottom.

mod body;
mod chart;
mod closet;
mod details;
mod entries;
mod form;
mod header;
mod icon;
mod list;
mod lists;
mod picker;
mod status;
#[cfg(test)]
mod tests;

use jiff::{Timestamp, tz::TimeZone};
use ratatui::{
    Frame,
    buffer::Buffer,
    layout::{Constraint, Layout, Margin, Rect},
};

use crate::tui::{
    app::{App, ListView, Mode, Overlay, Pane, Selection},
    draw::header::Header,
    frame::{self, lines::rule},
    help,
    mouse::ScreenLayout,
    pictures::PictureCache,
};

/// The room between the right pane and its content: 1 cell at each side, 1 row at the top and
/// at the bottom. The rules of a list still cross the whole pane. The header takes the bare
/// pane, as in wettr, because `frame::draw_header` keeps its own gap left of the icon.
const PADDING: Margin = Margin::new(1, 1);

/// The time of a draw and the zone of the computer, so a test draws a fixed minute.
#[derive(Debug, Clone)]
pub(crate) struct Clock {
    pub(crate) now: Timestamp,
    pub(crate) zone: TimeZone,
}

impl Clock {
    /// The clock of the computer.
    pub(crate) fn system() -> Self {
        Self {
            now: Timestamp::now(),
            zone: TimeZone::system(),
        }
    }
}

/// The left pane and the right pane, and what frames them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Panes {
    /// The areas for the content. In the maximal layout, they are inside the boxes.
    lists: Rect,
    content: Rect,
    border: Border,
}

/// The frame of the panes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Border {
    /// The minimal layout: one line between the panes.
    Line,
    /// The maximal layout: the box of the left pane and the box of the right pane.
    Boxes { lists: Rect, content: Rect },
}

/// One frame. The scroll and the mouse depend on the terminal size. For this reason, the draw
/// also stores the visible rows and the screen areas in the app.
pub(crate) fn draw(
    frame: &mut Frame<'_>,
    app: &mut App,
    pictures: &mut PictureCache,
    clock: &Clock,
) {
    let [main, bar, message] = Layout::vertical([
        Constraint::Min(0),
        Constraint::Length(1),
        Constraint::Length(1),
    ])
    .areas(frame.area());
    let title = content_title(app);
    let panes = draw_panes(frame.buffer_mut(), app.panes, app.pane, main, &title);
    app.mouse.layout = ScreenLayout {
        screen: frame.area(),
        lists: panes.lists,
        content: panes.content,
        ..ScreenLayout::default()
    };
    let entry_rules = entries::draw_entries(frame, app, pictures, panes.lists);
    draw_rules(frame.buffer_mut(), panes.lists, &entry_rules);
    let focused = app.pane == Pane::Content;
    let content_rules = draw_content(frame, app, pictures, panes.content, focused);
    draw_rules(frame.buffer_mut(), panes.content, &content_rules);
    let buffer = frame.buffer_mut();
    let inactive = match app.pane {
        Pane::Lists => panes.content,
        Pane::Content => panes.lists,
    };
    frame::dim_pane(buffer, Some(inactive));
    join_rules(buffer, &panes, app.pane, &entry_rules, &content_rules);
    status::draw_bar(frame, app, bar, clock);
    status::draw_message(frame, app, message);
    draw_dialog(frame, app, main, panes.content);
    if app.mode() == Mode::Help {
        help::draw(frame);
    }
    if app.overlay.is_some() || app.mode() == Mode::Help {
        // A terminal draws a picture above the cells, so an overlay hides every picture.
        pictures.hide();
    }
}

/// The item form over the panes, and the picker over the right pane. The picker of the form
/// sits on top of the form.
fn draw_dialog(frame: &mut Frame<'_>, app: &App, main: Rect, content: Rect) {
    match &app.overlay {
        Some(Overlay::Form(item_form)) => {
            form::draw_form(frame, app, item_form, main);
            if let Some(open) = &item_form.picker {
                picker::draw_picker(frame, app, open, content);
            }
        }
        Some(Overlay::Picker(open)) => picker::draw_picker(frame, app, open, content),
        _ => {}
    }
}

/// The header and the view of the selected entry in `pane`. Returns the rows of its rules.
fn draw_content(
    frame: &mut Frame<'_>,
    app: &mut App,
    pictures: &mut PictureCache,
    pane: Rect,
    focused: bool,
) -> Vec<u16> {
    let area = pane.inner(PADDING);
    let header = match app.selection() {
        Selection::Closet => Some(Header::closet(&app.library)),
        Selection::Lists => Some(Header::lists(&app.library)),
        Selection::List(_) => app
            .selected_list()
            .map(|list| Header::list(&app.library, list)),
    };
    let Some(header) = header else {
        body::draw_body(frame, app, area, Vec::new());
        return Vec::new();
    };
    let header_area = Rect {
        height: area.bottom().saturating_sub(pane.y),
        width: area.right().saturating_sub(pane.x),
        ..pane
    };
    let below = header::draw_header(frame, &header, pictures, header_area, focused);
    let mut rules: Vec<u16> = below.map(|below| below.y - 1).into_iter().collect();
    let below = below.map_or_else(
        || Rect {
            y: area.bottom(),
            height: 0,
            ..area
        },
        |below| Rect {
            y: below.y,
            height: below.height,
            ..area
        },
    );
    match app.selection() {
        Selection::Closet => closet::draw_closet(frame, app, below),
        Selection::Lists => lists::draw_lists(frame, app, below),
        Selection::List(_) if app.list_view == ListView::Details => {
            rules.extend(details::draw_details(frame, app, below));
        }
        Selection::List(_) => rules.extend(list::draw_list(frame, app, below)),
    }
    rules
}

/// The title of the box of the right pane: the name of the selected entry.
fn content_title(app: &App) -> String {
    match app.selection() {
        Selection::Closet => "Closet".to_owned(),
        Selection::Lists => "Lists".to_owned(),
        Selection::List(_) => app
            .selected_list()
            .map_or_else(String::new, |list| list.name.clone()),
    }
}

/// A dim line across `pane` on each row of `rows`.
fn draw_rules(buffer: &mut Buffer, pane: Rect, rows: &[u16]) {
    for &y in rows {
        rule(
            buffer,
            Rect {
                y,
                height: 1,
                ..pane
            },
        );
    }
}

/// Splits `area` into the two panes and draws their frame: the line of the minimal layout or
/// the titled boxes of the maximal layout. The box of the pane with the focus takes the accent.
/// A hidden left pane has no area.
fn draw_panes(
    buffer: &mut Buffer,
    frame_panes: frame::Panes,
    focus: Pane,
    area: Rect,
    content_title: &str,
) -> Panes {
    let list_shown = frame_panes.list_shown();
    if frame_panes.layout() == frame::Layout::Minimal {
        let (lists, split, content) = frame::split(area, list_shown);
        frame::divider(buffer, split);
        return Panes {
            lists,
            content,
            border: Border::Line,
        };
    }
    let (lists_box, content_box) = frame::split_boxed(area, list_shown);
    let lists_active = focus == Pane::Lists;
    let content = frame::pane_box(buffer, content_box, content_title, !lists_active);
    let lists = frame::pane_box(buffer, lists_box, "glisr", lists_active);
    Panes {
        lists,
        content,
        border: Border::Boxes {
            lists: lists_box,
            content: content_box,
        },
    }
}

/// In the maximal layout, the rules of both panes meet the sides of their box (`├────┤`). It
/// runs after the dim, so the joined row keeps the colour of the border.
fn join_rules(
    buffer: &mut Buffer,
    panes: &Panes,
    focus: Pane,
    entry_rules: &[u16],
    content_rules: &[u16],
) {
    let Border::Boxes { lists, content } = panes.border else {
        return;
    };
    let lists_active = focus == Pane::Lists;
    for &y in entry_rules {
        frame::join_rule(buffer, lists, y, lists_active);
    }
    for &y in content_rules {
        frame::join_rule(buffer, content, y, !lists_active);
    }
}
