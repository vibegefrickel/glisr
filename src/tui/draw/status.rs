//! The two bottom rows. The status bar works as the status line of vim: the mode block at the
//! left, the item of the buffer, the counts of the library in the middle, and at the right the
//! measure of the chart, the order of the rows and the clock. Under it, the message row shows
//! the filter input, an error, a notice or the hint.

use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Style},
    text::Span,
};
use tuilibr::time;

use crate::tui::{
    app::{App, Mode, Overlay, Pane, Selection, remove_question},
    draw::Clock,
    format,
    frame::{self, BarText, BarView, ModeView, OmniboxView, Tone},
};

/// The bar, left to right: the mode block, the item of the buffer, the counts centered in the
/// free room, the measure, the order and the clock.
pub(super) fn draw_bar(frame: &mut Frame<'_>, app: &App, area: Rect, clock: &Clock) {
    let mode = app.mode();
    let library = &app.library;
    let view = BarView {
        mode: ModeView {
            name: mode.name().to_owned(),
            short_name: mode.letter().to_string(),
            color: mode_color(mode),
        },
        left: left_group(app),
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

/// The item of the buffer as a pill while the buffer holds a row, else nothing.
fn left_group(app: &App) -> Vec<Span<'static>> {
    app.buffer
        .and_then(|buffer| app.library.item(buffer.item))
        .map_or_else(Vec::new, |item| {
            vec![
                Span::raw(" "),
                Span::styled(format!(" {} ", item.name), frame::pill()),
            ]
        })
}

/// The measure of the chart and the order of the rows, while a list shows. The stored order
/// shows nothing. The details show the measure of the pie.
fn right_groups(app: &App) -> Vec<String> {
    match app.selection() {
        Selection::List(_) if app.shows_details() => {
            vec![format!("pie {}", format::measure_name(app.measure))]
        }
        Selection::List(_) => {
            let mut groups = vec![format!("chart {}", format::measure_name(app.measure))];
            if let Some(order) = app.order.name() {
                groups.push(format!("sort {order}"));
            }
            groups
        }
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
    } else if let Some(Overlay::Prompt(prompt)) = &app.overlay {
        OmniboxView::Typed {
            prompt: Span::raw(prompt.kind.label()),
            field: &prompt.field,
            right: Some(Span::raw("enter save · esc cancel")),
            cursor: true,
        }
    } else if let Some(Overlay::Question(question)) = &app.overlay {
        OmniboxView::Question(remove_question(&question.text))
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

/// The main keys of the pane with the focus and its view. `?` shows every key.
fn hint(app: &App) -> String {
    match (app.pane, app.selection()) {
        (Pane::Lists, Selection::List(_)) => {
            "R rename · e describe · s star · x remove · ? help".to_owned()
        }
        (Pane::Lists, Selection::Lists) => "a add a list · ? help".to_owned(),
        (Pane::Lists, Selection::Closet) => "enter open · ? help".to_owned(),
        (Pane::Content, Selection::Closet) => {
            "a add · e edit · c category · M merge · x remove · ? help".to_owned()
        }
        (Pane::Content, Selection::Lists) => {
            "a add · R rename · e describe · s star · x remove · ? help".to_owned()
        }
        (Pane::Content, Selection::List(_)) if app.shows_details() => {
            "a add link · e edit · J K move · enter open · x remove · tab rows · ? help".to_owned()
        }
        (Pane::Content, Selection::List(_)) => format!(
            "a add · e edit · + - qty · w C % u ! $ v flags · t: {} · ? help",
            format::measure_name(app.measure)
        ),
    }
}

/// The colour of the mode block names the mode without the text, as in wettr and youtr.
const fn mode_color(mode: Mode) -> Color {
    match mode {
        Mode::Normal => Color::Red,
        Mode::Filter => Color::Blue,
        Mode::Help => Color::LightCyan,
        Mode::Edit => Color::Green,
        Mode::Pick => Color::Magenta,
        Mode::Confirm => Color::Yellow,
    }
}
