//! The bottom rows. The status bar shows the mode, the tabs, the adventure of the selected
//! transport and the link to the sources of Transitous. The message row shows a question, an
//! error, a notice or the hint of the keys.

use ratatui::{Frame, layout::Rect, style::Color, text::Span};
use tuilibr::time;

use crate::{
    transit::SOURCES,
    tui::{
        clock::Clock,
        frame::{self, BarText, BarView, ModeView, OmniboxView, Tone, truncate_width},
        prefix,
        tabs::TabBar,
        transport::{
            app::{App, Mode, Overlay, Pane},
            keys::PREFIXES,
        },
    },
};

/// How many cells of the name the right edge shows.
const NAME_CELLS: usize = 30;

/// The keys after a pending prefix, only in the normal mode.
fn prefix_hint(app: &App) -> Option<BarText> {
    (app.mode() == Mode::Normal)
        .then(|| prefix::hint(&PREFIXES, app.keys.pending()))
        .flatten()
}

/// The bar, left to right: the mode block, the tabs, a note while a search runs, the name of the
/// adventure of the selected transport and the attribution of Transitous. The name drops first
/// on a narrow screen.
pub(super) fn draw_bar(
    frame: &mut Frame<'_>,
    app: &App,
    area: Rect,
    clock: &Clock,
    tabs: &mut TabBar,
) {
    let mode = app.mode();
    let mut right: Vec<String> = app
        .selected_transport()
        .and_then(|transport| app.transport_adventure(transport))
        .map(|adventure| truncate_width(&adventure.name, NAME_CELLS))
        .into_iter()
        .collect();
    right.push(SOURCES.to_owned());
    let searching = (app.searching.is_some() || app.lookup.is_some())
        .then(|| Span::styled(" searching…", frame::note()));
    let view = BarView {
        mode: ModeView {
            name: mode.name().to_owned(),
            short_name: mode.name().chars().take(1).collect(),
            color: mode_color(mode),
        },
        left: tabs.spans().into_iter().chain(searching).collect(),
        middle: prefix_hint(app).into_iter().collect(),
        right,
        time: time::bar_time(&clock.now.to_zoned_datetime(clock.zone.clone())),
        icons: Vec::new(),
    };
    let areas = frame::draw_bar(frame, view, area, tabs.current.index());
    tabs.take_areas(areas);
}

/// The message row, in this order: the command line, a question, an error, a notice, else the
/// hint.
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
        Some(Overlay::Question(question)) => OmniboxView::Question(question.view()),
        _ => match &app.status.error {
            Some(error) => status(error, Tone::Alert),
            None if !app.status.text.is_empty() => status(&app.status.text, Tone::Note),
            None => status(hint, Tone::Note),
        },
    };
    frame::draw_omnibox(frame, inset, &view);
}

/// The main keys of the state. `?` shows every key.
fn hint(app: &App) -> &'static str {
    if app.overlay == Some(Overlay::Search) {
        return "tab from / to · → completion · ↑ ↓ day · enter search · esc leave";
    }
    let Some(transport) = app.selected_transport() else {
        return match (app.pane, app.shown_results()) {
            (Pane::Detail, Some(_)) => {
                "j k result · a enter save · o d bahn.de · h list · s search · ? help"
            }
            _ => "s enter search · j k transports · l results · H L tabs · ? help · q quit",
        };
    };
    let linked = transport.adventure.is_some();
    match (app.pane, transport.back.is_some(), linked) {
        (Pane::Detail, true, _) => "j k way · o d bahn.de · x remove · h list · ? help",
        (_, false, true) => "R way back · x remove · A unlink · g r routes · o d bahn.de · ? help",
        (_, false, false) => "R way back · x remove · A link · o d bahn.de · s search · ? help",
        (_, true, true) => "x remove · A unlink · g r routes · o d bahn.de · s search · ? help",
        (_, true, false) => "x remove · A link · o d bahn.de · o l l.de · s search · ? help",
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
