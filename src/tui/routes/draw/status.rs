//! The two bottom rows: the status bar with the mode, the tabs and the name of the selected
//! adventure, and the message row with the filter input, an error or a notice.

use ratatui::{Frame, layout::Rect, style::Color, text::Span};
use tuilibr::time;

use crate::tui::{
    clock::Clock,
    frame::{self, BarView, ModeView, OmniboxView, Tone, truncate_width},
    routes::app::{App, Mode},
    tabs::TabBar,
};

/// How many cells of the name the right edge shows.
const NAME_CELLS: usize = 30;

/// The bar, left to right: the mode block, the tabs, and the name of the selected adventure.
pub(super) fn draw_bar(
    frame: &mut Frame<'_>,
    app: &App,
    area: Rect,
    clock: &Clock,
    tabs: &mut TabBar,
) {
    let mode = app.mode();
    let right = app.selected().map_or_else(Vec::new, |adventure| {
        vec![truncate_width(&adventure.name, NAME_CELLS)]
    });
    let view = BarView {
        mode: ModeView {
            name: mode.name().to_owned(),
            short_name: mode.name().chars().take(1).collect(),
            color: mode_color(mode),
        },
        left: tabs.spans(),
        middle: Vec::new(),
        right,
        time: time::bar_time(&clock.now.to_zoned_datetime(clock.zone.clone())),
        icons: Vec::new(),
    };
    let areas = frame::draw_bar(frame, view, area, tabs.current.index());
    tabs.take_areas(areas);
}

/// The message row goes through the shared omnibox: the typed filter, an error in red or a
/// notice.
pub(super) fn draw_message(frame: &mut Frame<'_>, app: &App, area: Rect) {
    let inset = Rect::new(
        area.x + 1,
        area.y,
        area.width.saturating_sub(1),
        area.height,
    );
    let view = if app.filtering() {
        OmniboxView::Typed {
            prompt: Span::raw("/"),
            field: &app.filter,
            right: None,
            cursor: true,
        }
    } else if let Some(error) = &app.status.error {
        OmniboxView::Status {
            text: error,
            tone: Tone::Alert,
            keep_end: false,
        }
    } else {
        OmniboxView::Status {
            text: &app.status.text,
            tone: Tone::Note,
            keep_end: false,
        }
    };
    frame::draw_omnibox(frame, inset, &view);
}

/// The colour of the mode block names the mode without the text, as in the Weather tab.
const fn mode_color(mode: Mode) -> Color {
    match mode {
        Mode::Normal => Color::Red,
        Mode::Filter => Color::Blue,
        Mode::Help => Color::LightCyan,
    }
}
