//! The screen of the Routes tab: the list of the adventures and the details of the selected
//! adventure, beside each other, and the status bar and the message row at the bottom.

mod below;
mod boxes;
mod details;
mod forecast;
mod list;
pub(in crate::tui::routes) mod map;
mod pois;
mod status;
#[cfg(test)]
mod tests;

use ratatui::{
    Frame,
    buffer::Buffer,
    layout::{Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
};

use tuilibr::icons::{IconPicture, Look};

use crate::{
    model::{Activity, PoiGroup, TrackKind},
    tui::{
        clock::Clock,
        command, frame,
        gear::{colors::kind_color, format::kind_icon},
        picker::{PickerView, draw_picker},
        pictures::{PictureCache, PictureKey},
        routes::{
            app::{App, LIST_PICKER_TITLE, Mode, Overlay, PLACE_PICKER_TITLE, Pane},
            help,
            mouse::ScreenLayout,
        },
        tabs::{Tab, TabBar},
    },
};

// The tracks, the areas and the marker take plain RGB, not the slots of the terminal theme: a
// theme gives soft tones that fade on the softened tiles of the map.

/// The colour of the planned track: plain magenta. Plain blue was too dark in the profile.
const PLANNED_COLOR: Color = Color::Rgb(255, 0, 255);
/// The colour of the tracked track: plain green.
const TRACKED_COLOR: Color = Color::Rgb(0, 255, 0);

/// The one colour of all protected areas: plain red, apart from the green and the magenta of
/// the tracks.
pub(crate) const AREA_COLOR: Color = Color::Rgb(255, 0, 0);

/// The colour of the marker of the profile, in the profile and on the map: plain red.
pub(crate) const MARKER_COLOR: Color = Color::Rgb(255, 0, 0);

/// The colour of the POIs of `group`, from the terminal palette, on the tile map, the braille map,
/// the legend and the boxes. As agendr gives each calendar a free slot, the POIs keep away from
/// the colours with a meaning: green and magenta for the tracks and red for the areas and the
/// marker.
pub(crate) const fn poi_color(group: PoiGroup) -> Color {
    match group {
        PoiGroup::Water => Color::Cyan,
        PoiGroup::Food => Color::Yellow,
        PoiGroup::Sights => Color::LightBlue,
        PoiGroup::StayAndGo => Color::White,
    }
}
/// The planned track under a tracked track keeps its magenta, dimmed, in the braille map and the
/// profile.
const UNDER_MODIFIER: Modifier = Modifier::DIM;
/// The opacity of the planned track under a tracked track on the tile map: a clearly weaker
/// magenta that lets the map show through.
const UNDER_ALPHA: u8 = 140;
/// The opacity of the tracked track on the tile map: three quarters, so the magenta of the planned
/// track shows through where both tracks overlap. The white edge under the green keeps it readable
/// on all three map layers.
const TRACKED_ALPHA: u8 = 0xc0;

/// The colour of a track, in the braille map and in the picture of the tiles.
pub(crate) const fn track_color(kind: TrackKind) -> Color {
    match kind {
        TrackKind::Planned => PLANNED_COLOR,
        TrackKind::Tracked => TRACKED_COLOR,
    }
}

/// The style of a track in the braille map and the profile: its colour, dimmed when the track
/// is not `on_top`. The track on top removes the dim of a cell that the track below drew.
pub(crate) const fn track_style(kind: TrackKind, on_top: bool) -> Style {
    let style = Style::new().fg(track_color(kind));
    if on_top {
        style.remove_modifier(UNDER_MODIFIER)
    } else {
        style.add_modifier(UNDER_MODIFIER)
    }
}

/// The opacity of a track on the tile map.
pub(crate) const fn track_alpha(kind: TrackKind, on_top: bool) -> u8 {
    match (kind, on_top) {
        (_, false) => UNDER_ALPHA,
        (TrackKind::Planned, true) => u8::MAX,
        (TrackKind::Tracked, true) => TRACKED_ALPHA,
    }
}

/// The icon of an activity: the picture of its list kind, so an adventure and its packing list
/// show the same icon in the same badge colour.
fn activity_icon(pictures: &mut PictureCache, activity: Activity) -> IconPicture<'_, PictureKey> {
    let kind = activity.list_kind();
    pictures.icon(kind_icon(kind), Look::badge(kind_color(kind)))
}

/// The list pane and the details pane, and what frames them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Panes {
    /// The areas for the content. In the maximal layout, they are inside the boxes.
    list: Rect,
    details: Rect,
    /// The boxes of the maximal layout, for the joined rules.
    boxes: Option<(Rect, Rect)>,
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
    // Each draw asks again for the map that it misses.
    app.map.wanted = None;
    let message_rows =
        status::message_rows(app, frame.area().width).clamp(1, (frame.area().height / 3).max(1));
    let [main, bar, message] = Layout::vertical([
        Constraint::Min(0),
        Constraint::Length(1),
        Constraint::Length(message_rows),
    ])
    .areas(frame.area());
    let panes = draw_panes(frame.buffer_mut(), app, main);
    app.mouse.layout = ScreenLayout {
        screen: frame.area(),
        adventures: panes.list,
        details: panes.details,
        entries: Vec::new(),
        boxes: Vec::new(),
        picker: None,
    };
    let group_rule = list::draw_list(frame, app, pictures, panes.list);
    let header_rules = details::draw_details(frame, app, pictures, clock, panes.details);
    let buffer = frame.buffer_mut();
    let inactive = match app.pane {
        Pane::Adventures => panes.details,
        Pane::Details => panes.list,
    };
    frame::dim_pane(buffer, Some(inactive));
    join_rules(buffer, &panes, app.pane, group_rule, header_rules);
    status::draw_bar(frame, app, bar, clock, tabs);
    status::draw_message(frame, app, message);
    if let Some(picker) = app.list_picker() {
        let choices = app.list_choices(picker);
        let view = PickerView {
            title: LIST_PICKER_TITLE,
            filter: &picker.filter,
            cursor: picker.cursor,
            choices: &choices,
        };
        app.mouse.layout.picker = Some(draw_picker(frame, &view, panes.details));
    }
    if let Some(picker) = app.place_picker() {
        let choices = App::place_choices(picker);
        let view = PickerView {
            title: PLACE_PICKER_TITLE,
            filter: &picker.filter,
            cursor: picker.cursor,
            choices: &choices,
        };
        app.mouse.layout.picker = Some(draw_picker(frame, &view, panes.details));
    }
    if overlay_shows(app) {
        // The box covers the pictures under it, and the other pictures stay.
        pictures.cover();
    }
    if app.mode() == Mode::Help {
        match app.overlay {
            Some(Overlay::Commands) => command::help::draw(frame, command::of(Tab::Routes)),
            Some(Overlay::Sources) => {
                help::draw_sources(
                    frame,
                    clock.zone.to_datetime(clock.now).year(),
                    &app.offline_dates,
                );
            }
            _ => help::draw(frame),
        }
    }
}

/// `true` while a picker or the help covers a part of the screen. The pictures then lie under the
/// cells, and the selected entry draws without its ground, so that the ground does not hide its
/// icon.
pub(super) fn overlay_shows(app: &App) -> bool {
    app.list_picker().is_some() || app.place_picker().is_some() || app.mode() == Mode::Help
}

/// Splits `area` into the two panes and draws their frame: the line of the minimal layout or
/// the titled boxes of the maximal layout. A hidden list has no area.
fn draw_panes(buffer: &mut Buffer, app: &App, area: Rect) -> Panes {
    let list_shown = app.panes.list_shown();
    if app.panes.layout() == frame::Layout::Minimal {
        let (list, split, details) = frame::split(area, list_shown);
        frame::divider(buffer, split);
        return Panes {
            list,
            details,
            boxes: None,
        };
    }
    let (list_box, details_box) = frame::split_boxed(area, list_shown);
    let list_active = app.pane == Pane::Adventures;
    let details = frame::pane_box(buffer, details_box, "Details", !list_active);
    let list = frame::pane_box(buffer, list_box, "Adventures", list_active);
    Panes {
        list,
        details,
        boxes: Some((list_box, details_box)),
    }
}

/// In the maximal layout, the rule between the groups and the rule under the header meet the
/// sides of their box. It runs after the dim, so the joined row keeps the colour of the border.
fn join_rules(
    buffer: &mut Buffer,
    panes: &Panes,
    focus: Pane,
    group_rule: Option<u16>,
    header_rules: Vec<u16>,
) {
    let Some((list_box, details_box)) = panes.boxes else {
        return;
    };
    let list_active = focus == Pane::Adventures;
    if let Some(y) = group_rule {
        frame::join_rule(buffer, list_box, y, list_active);
    }
    for y in header_rules {
        frame::join_rule(buffer, details_box, y, !list_active);
    }
}
