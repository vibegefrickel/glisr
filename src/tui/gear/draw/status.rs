//! The bottom rows. The status bar works as the status line of vim. The left shows the mode block
//! and the item of the buffer. The middle shows the counts of the library. The right shows the
//! selected list, the measure of the chart, the order of the rows and the clock. Under it, the
//! message row shows the filter input, a prompt, an error, a notice or the hint. The draft of a
//! description grows over more rows, as the draft of schnattr does.

use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Style},
    text::Span,
};
use tuilibr::time;

use crate::{
    model::List,
    tui::gear::{
        app::{App, ContentLine, Mode, Overlay, Pane, Selection, remove_question},
        draw::Clock,
        format,
        frame::{self, BarText, BarView, ModeView, OmniboxView, Tone, truncate_width},
        keys::PREFIXES,
        tabs::TabBar,
    },
    tui::{prefix, prompt},
};

/// The prompt of the first row of a draft and the indent of the rows below it, as in schnattr.
const DRAFT_PROMPT: &str = "❯ ";
/// The keys of a draft, in the middle of the bar while the draft is open.
const DRAFT_KEYS: &str = "enter save · ⌥enter newline · ^g editor · esc cancel";
/// The most cells of the name of the selected list in the bar, as the chat title of schnattr.
const LIST_CELLS: usize = 40;

/// The bar, left to right: the mode block, the item of the buffer, the counts centered in the
/// free room, the measure, the order and the clock.
pub(super) fn draw_bar(
    frame: &mut Frame<'_>,
    app: &App,
    area: Rect,
    clock: &Clock,
    tabs: &mut TabBar,
) {
    let mode = app.mode();
    let library = &app.library;
    let view = BarView {
        mode: ModeView {
            name: mode.name().to_owned(),
            short_name: mode.letter().to_string(),
            color: mode_color(mode),
        },
        left: tabs.spans().into_iter().chain(left_group(app)).collect(),
        middle: vec![
            prefix::hint(
                &PREFIXES,
                app.keys.pending().filter(|_| app.mode() == Mode::Normal),
            )
            .unwrap_or_else(|| BarText {
                parts: vec![if drafting(app) {
                    DRAFT_KEYS.to_owned()
                } else {
                    format!(
                        "{} · {}",
                        format::count(library.lists.len(), "list", "lists"),
                        format::count(library.items.len(), "item", "items")
                    )
                }],
                style: Style::new(),
                keep_end: false,
            }),
        ],
        right: right_groups(app),
        time: time::bar_time(&clock.now.to_zoned_datetime(clock.zone.clone())),
        icons: Vec::new(),
    };
    let areas = frame::draw_bar(frame, view, area, tabs.current.index());
    tabs.take_areas(areas);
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

/// The selected list with its kind, then the measure of the chart in the details or the order
/// of the rows. The stored order shows nothing.
fn right_groups(app: &App) -> Vec<String> {
    let mut groups: Vec<String> = current_list(app)
        .map(|list| {
            let name = truncate_width(&list.name, LIST_CELLS);
            format!("{}: {name}", list.kind.name())
        })
        .into_iter()
        .collect();
    match app.selection() {
        Selection::List(_) if app.shows_details() => {
            groups.push(format!("chart {}", format::measure_name(app.measure)));
        }
        Selection::List(_) => groups.extend(app.order.name().map(|order| format!("sort {order}"))),
        Selection::Closet | Selection::Lists => {}
    }
    groups
}

/// The list of the left pane, or in the lists table the list under the cursor of the right pane.
fn current_list(app: &App) -> Option<&List> {
    match app.selection() {
        Selection::List(_) => app.selected_list(),
        Selection::Lists => match app.content_line()? {
            ContentLine::List(id) => app.library.list(id),
            _ => None,
        },
        Selection::Closet => None,
    }
}

/// `true` while the multi-line draft of a description is open.
const fn drafting(app: &App) -> bool {
    matches!(&app.overlay, Some(Overlay::Prompt(prompt)) if prompt.kind.multi_line())
}

/// The rows of the message row at `width`: 1, or the wrapped rows of a draft.
pub(super) fn message_rows(app: &App, width: u16) -> u16 {
    let width = width.saturating_sub(1);
    let hint = hint(app, width);
    frame::omnibox_rows(&message_view(app, &hint), width)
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
    let hint = hint(app, inset.width);
    frame::draw_omnibox(frame, inset, &message_view(app, &hint));
}

/// What the message row shows, in this order: the command line, the filter, a draft or a prompt
/// with its error, a question, an error, a notice, else `hint`.
fn message_view<'a>(app: &'a App, hint: &'a str) -> OmniboxView<'a> {
    if let Some(Overlay::Command(line)) = &app.overlay {
        line.view()
    } else if app.filtering() {
        OmniboxView::Typed {
            prompt: Span::raw("/"),
            field: app.filter(),
            right: None,
            cursor: true,
        }
    } else if let Some(Overlay::Prompt(prompt)) = &app.overlay
        && prompt.kind.multi_line()
    {
        OmniboxView::Draft {
            prompt: prompt::label(DRAFT_PROMPT, app.status.error.as_deref()),
            field: &prompt.field,
            cursor: true,
        }
    } else if let Some(Overlay::Prompt(prompt)) = &app.overlay {
        OmniboxView::Typed {
            prompt: prompt::label(prompt.kind.label(), app.status.error.as_deref()),
            field: &prompt.field,
            right: Some(Span::raw("enter save · ^g editor · esc cancel")),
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
            text: hint,
            tone: Tone::Note,
            keep_end: false,
        }
    }
}

/// The main keys of the pane with the focus and its view. `?` shows every key. `g r` comes
/// last and only when the row has room, so a narrow row never cuts `? help`.
fn hint(app: &App, width: u16) -> String {
    let mut text = pane_hint(app);
    if app.has_adventure()
        && text.chars().count() + GO_ROUTES_HINT.chars().count() <= usize::from(width)
    {
        text.push_str(GO_ROUTES_HINT);
    }
    text
}

/// The hint of `gr`, for a list with an adventure.
const GO_ROUTES_HINT: &str = " · g r adventure";

/// The hint of the pane without the entries that depend on the data.
fn pane_hint(app: &App) -> String {
    match (app.pane, app.selection()) {
        (Pane::Lists, Selection::List(_)) => {
            "R rename · e describe · s star · x remove · ? help".to_owned()
        }
        (Pane::Lists, Selection::Lists) => "a add a list · ? help".to_owned(),
        (Pane::Lists, Selection::Closet) => "enter open · ? help".to_owned(),
        (Pane::Content, Selection::Closet) => {
            "a add · e edit · c category · :merge · x remove · ? help".to_owned()
        }
        (Pane::Content, Selection::Lists) => {
            "a add · R rename · e describe · s star · x remove · ? help".to_owned()
        }
        (Pane::Content, Selection::List(_)) if app.shows_details() => format!(
            "a add link · e edit · J K move · enter open · t: {} · tab rows · ? help",
            format::measure_name(app.measure)
        ),
        (Pane::Content, Selection::List(_)) => {
            "a add · e edit · + - qty · w C % u ! $ v flags · tab details · ? help".to_owned()
        }
    }
}

/// The colour of the mode block names the mode without the text, as in the Weather tab and youtr.
const fn mode_color(mode: Mode) -> Color {
    match mode {
        Mode::Normal => Color::Red,
        Mode::Filter => Color::Blue,
        Mode::Help => Color::LightCyan,
        Mode::Edit => Color::Green,
        Mode::Pick => Color::Magenta,
        Mode::Confirm => Color::Yellow,
        Mode::Command => Color::LightBlue,
    }
}
