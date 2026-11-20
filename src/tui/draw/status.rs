//! The two bottom rows. The status bar works as the status line of vim: the mode block at the
//! left, the app name, the counts of the library in the middle, and at the right the measure of
//! the chart and the clock. Under it, the message row shows the filter input, an error, a
//! notice or the hint.

use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Style},
    text::Span,
};
use tuilibr::time;

use crate::tui::{
    app::{App, Mode, Selection},
    draw::Clock,
    format,
    frame::{self, BarText, BarView, ModeView, OmniboxView, Tone},
};

/// The bar, left to right: the mode block, the app name, the counts centered in the free room,
/// the measure and the clock.
pub(super) fn draw_bar(frame: &mut Frame<'_>, app: &App, area: Rect, clock: &Clock) {
    let mode = app.mode();
    let library = &app.library;
    let view = BarView {
        mode: ModeView {
            name: mode.name().to_owned(),
            short_name: mode.letter().to_string(),
            color: mode_color(mode),
        },
        left: vec![Span::raw("glisr")],
        middle: vec![BarText {
            parts: vec![format!(
                "{} · {}",
                format::count(library.lists.len(), "list", "lists"),
                format::count(library.items.len(), "item", "items")
            )],
            style: Style::new(),
            keep_end: false,
        }],
        right: right_groups(app),
        time: time::bar_time(&clock.now.to_zoned_datetime(clock.zone.clone())),
        icons: Vec::new(),
    };
    frame::draw_bar(frame, view, area, 0);
}

/// The measure of the chart, while a list shows.
fn right_groups(app: &App) -> Vec<String> {
    match app.selection() {
        Selection::List(_) => vec![format!("chart {}", format::measure_name(app.measure))],
        Selection::Closet | Selection::Lists => Vec::new(),
    }
}

/// The message row goes through the shared omnibox. It shows the typed filter, the error in
/// red, a notice, or the hint of the keys.
pub(super) fn draw_message(frame: &mut Frame<'_>, app: &App, area: Rect) {
    let inset = Rect::new(
        area.x + 1,
        area.y,
        area.width.saturating_sub(1),
        area.height,
    );
    let hint = hint(app);
    let view = if app.filtering() {
        OmniboxView::Typed {
            prompt: Span::raw("/"),
            field: app.filter(),
            right: None,
            cursor: true,
        }
    } else if let Some(error) = &app.status.error {
        OmniboxView::Status {
            text: error,
            tone: Tone::Alert,
            keep_end: false,
        }
    } else if !app.status.text.is_empty() {
        OmniboxView::Status {
            text: &app.status.text,
            tone: Tone::Note,
            keep_end: false,
        }
    } else {
        OmniboxView::Status {
            text: &hint,
            tone: Tone::Note,
            keep_end: false,
        }
    };
    frame::draw_omnibox(frame, inset, &view);
}

/// The keys that fit the view: `t` with the current measure in a list, `?` everywhere.
fn hint(app: &App) -> String {
    match app.selection() {
        Selection::List(_) => format!("t: {} · ? help", format::measure_name(app.measure)),
        Selection::Closet | Selection::Lists => "? help".to_owned(),
    }
}

/// The colour of the mode block names the mode without the text, as in wettr and youtr.
const fn mode_color(mode: Mode) -> Color {
    match mode {
        Mode::Normal => Color::Red,
        Mode::Filter => Color::Blue,
        Mode::Help => Color::LightCyan,
    }
}
