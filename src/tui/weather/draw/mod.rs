//! The screen: the place pane and the weather pane, beside each other or stacked, and the
//! status bar and the message row at the bottom.

pub(crate) mod bands;
mod header;
mod icon;
mod places;
mod status;
#[cfg(test)]
mod tests;
pub(crate) mod weather;

use ratatui::{
    Frame,
    buffer::Buffer,
    layout::{Constraint, Layout, Rect},
};

use crate::{
    tui::command,
    tui::pictures::PictureCache,
    tui::tabs::Tab,
    tui::weather::{
        app::{App, Mode, Overlay, Pane},
        frame::{self, lines::rule},
        help,
        mouse::ScreenLayout,
    },
};

pub(crate) use crate::tui::clock::Clock;
use crate::tui::tabs::TabBar;

/// The place pane and the weather pane, and what frames them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Panes {
    /// The areas for the content. In the maximal layout, they are inside the boxes.
    places: Rect,
    weather: Rect,
    border: Border,
}

/// The frame of the panes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Border {
    /// The minimal layout: one line between the panes.
    Line,
    /// The maximal layout: the place box and the weather box.
    Boxes { places: Rect, weather: Rect },
}

/// One frame. The scroll, the half-page keys and the mouse depend on the terminal size. For
/// this reason, the draw stores the visible rows and the screen areas in the app. A cache
/// without the Kitty protocol draws the glyphs.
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
    let title = weather::title(app);
    let panes = draw_panes(frame.buffer_mut(), app.panes, app.pane, main, &title);
    app.mouse.layout = ScreenLayout {
        screen: frame.area(),
        places: panes.places,
        weather: panes.weather,
        ..ScreenLayout::default()
    };
    let starred_rule = places::draw_places(frame, app, &mut *pictures, panes.places, clock.now);
    if let Some(y) = starred_rule {
        rule(
            frame.buffer_mut(),
            Rect {
                y,
                height: 1,
                ..panes.places
            },
        );
    }
    let header_rule = weather::draw_weather(frame, app, &mut *pictures, panes.weather, clock.now);
    let buffer = frame.buffer_mut();
    let inactive = match app.pane {
        Pane::Places => panes.weather,
        Pane::Weather => panes.places,
    };
    frame::dim_pane(buffer, Some(inactive));
    join_rules(buffer, &panes, app.pane, starred_rule, header_rule);
    status::draw_bar(frame, app, bar, clock, tabs);
    status::draw_message(frame, app, message);
    if app.mode() == Mode::Help {
        // The terminal draws a picture above the cells, so the help box hides the pictures.
        pictures.hide();
        match app.overlay {
            Some(Overlay::Commands) => command::help::draw(frame, command::of(Tab::Weather)),
            Some(Overlay::Sources) => help::draw_sources(frame),
            _ => help::draw(frame),
        }
    }
}

/// Splits `area` into the two panes and draws their frame: the line of the minimal layout or
/// the titled boxes of the maximal layout. The box of the pane with the focus takes the accent.
/// A hidden place list has no area.
fn draw_panes(
    buffer: &mut Buffer,
    frame_panes: frame::Panes,
    focus: Pane,
    area: Rect,
    weather_title: &str,
) -> Panes {
    let list_shown = frame_panes.list_shown();
    if frame_panes.layout() == frame::Layout::Minimal {
        let (places, split, weather) = frame::split(area, list_shown);
        frame::divider(buffer, split);
        return Panes {
            places,
            weather,
            border: Border::Line,
        };
    }
    let (place_box, weather_box) = frame::split_boxed(area, list_shown);
    let places_active = focus == Pane::Places;
    let weather = frame::pane_box(buffer, weather_box, weather_title, !places_active);
    let places = frame::pane_box(buffer, place_box, "Places", places_active);
    Panes {
        places,
        weather,
        border: Border::Boxes {
            places: place_box,
            weather: weather_box,
        },
    }
}

/// In the maximal layout, the line under the starred places and the rule under the header meet the
/// sides of their box (`├────┤`). It runs after the dim, so the
/// joined row keeps the color of the border.
fn join_rules(
    buffer: &mut Buffer,
    panes: &Panes,
    focus: Pane,
    starred_rule: Option<u16>,
    header_rule: Option<u16>,
) {
    let Border::Boxes { places, weather } = panes.border else {
        return;
    };
    let places_active = focus == Pane::Places;
    if let Some(y) = starred_rule {
        frame::join_rule(buffer, places, y, places_active);
    }
    if let Some(y) = header_rule {
        frame::join_rule(buffer, weather, y, !places_active);
    }
}
