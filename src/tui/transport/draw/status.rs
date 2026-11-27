//! The bottom rows. The status bar shows the mode, the tabs, the name of the selected adventure
//! and the link to the sources of Transitous. The message row shows a prompt, a question, an
//! error, a notice or the hint of the keys.

use ratatui::{Frame, layout::Rect, style::Color, text::Span};
use tuilibr::time;

use crate::{
    transit::SOURCES,
    tui::{
        clock::Clock,
        frame::{self, BarView, ModeView, OmniboxView, Tone, truncate_width},
        tabs::TabBar,
        transport::app::{App, Mode, Overlay, Pane},
    },
};

/// How many cells of the name the right edge shows.
const NAME_CELLS: usize = 30;
/// The keys of a prompt, at the right of the message row.
const PROMPT_KEYS: &str = "enter search · esc cancel";

/// The bar, left to right: the mode block, the tabs, a note while a search runs, the name of the
/// selected adventure and the attribution of Transitous. The name drops first on a narrow
/// screen.
pub(super) fn draw_bar(
    frame: &mut Frame<'_>,
    app: &App,
    area: Rect,
    clock: &Clock,
    tabs: &mut TabBar,
) {
    let mode = app.mode();
    let mut right: Vec<String> = app
        .selected()
        .map(|adventure| truncate_width(&adventure.name, NAME_CELLS))
        .into_iter()
        .collect();
    right.push(SOURCES.to_owned());
    let searching = app
        .searching
        .is_some()
        .then(|| Span::styled(" searching…", frame::note()));
    let view = BarView {
        mode: ModeView {
            name: mode.name().to_owned(),
            short_name: mode.name().chars().take(1).collect(),
            color: mode_color(mode),
        },
        left: tabs.spans().into_iter().chain(searching).collect(),
        middle: Vec::new(),
        right,
        time: time::bar_time(&clock.now.to_zoned_datetime(clock.zone.clone())),
        icons: Vec::new(),
    };
    let areas = frame::draw_bar(frame, view, area, tabs.current.index());
    tabs.take_areas(areas);
}

/// The message row, in this order: the command line, a prompt, a question, an error, a notice,
/// else the hint.
pub(super) fn draw_message(frame: &mut Frame<'_>, app: &App, area: Rect) {
    let inset = Rect::new(
        area.x + 1,
        area.y,
        area.width.saturating_sub(1),
        area.height,
    );
    let status = |text, tone| OmniboxView::Status {
        text,
        tone,
        keep_end: false,
    };
    let hint = hint(app);
    let view = match &app.overlay {
        Some(Overlay::Command(line)) => line.view(),
        Some(Overlay::Prompt(prompt)) => OmniboxView::Typed {
            prompt: Span::raw(prompt.kind.label()),
            field: &prompt.field,
            right: Some(Span::raw(PROMPT_KEYS)),
            cursor: true,
        },
        Some(Overlay::Question(question)) => OmniboxView::Question(question.view()),
        _ => match &app.status.error {
            Some(error) => status(error, Tone::Alert),
            None if !app.status.text.is_empty() => status(&app.status.text, Tone::Note),
            None => status(hint, Tone::Note),
        },
    };
    frame::draw_omnibox(frame, inset, &view);
}

/// The main keys of the pane with the focus. `?` shows every key.
fn hint(app: &App) -> &'static str {
    if app.selected().is_none() {
        return "a add · H L tabs · ? help · q quit";
    }
    match app.pane {
        Pane::Adventures => {
            "f search · x remove · a add · tab box · l trips · g r routes · o d bahn.de · o l l.de · ? help"
        }
        Pane::Trips => {
            "f search · x remove · a add · tab box · h list · o d bahn.de · o l l.de · ? help"
        }
    }
}

/// The colour of the mode block names the mode without the text, as in the other tabs.
const fn mode_color(mode: Mode) -> Color {
    match mode {
        Mode::Normal => Color::Red,
        Mode::Confirm => Color::Yellow,
        Mode::Pick => Color::Magenta,
        Mode::Help => Color::LightCyan,
        Mode::Edit => Color::Green,
        Mode::Command => Color::LightBlue,
    }
}
