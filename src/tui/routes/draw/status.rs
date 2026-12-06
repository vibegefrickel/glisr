//! The bottom rows. The status bar shows the mode, the tabs and the name of the selected
//! adventure. The message row shows the filter input, a prompt, a question, an error, a notice
//! or the hint of the keys. The draft of the notes grows over more rows.

use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Style},
    text::Span,
};
use tuilibr::time;

use crate::{
    model::{PoiGroup, Status},
    pois::facts,
    tracks::merge,
    tui::{
        clock::Clock,
        frame::{self, BarText, BarView, ModeView, OmniboxView, Tone, truncate_width},
        prefix, prompt,
        routes::app::{
            App, DetailBox, Mode, Overlay, merge_answer_count, merge_answers, merge_question,
        },
        routes::keys,
        tabs::TabBar,
    },
};

/// How many cells of the name the right edge shows.
const NAME_CELLS: usize = 30;
/// The prompt of the first row of a draft and the indent of the rows below it, as in schnattr.
const DRAFT_PROMPT: &str = "❯ ";
/// The keys of a draft, in the middle of the bar while the draft is open.
const DRAFT_KEYS: &str = "enter save · ⌥enter newline · ^g editor · esc cancel";
/// The keys of a one-line prompt, at the right of the message row.
const PROMPT_KEYS: &str = "enter save · ^g editor · esc cancel";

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
        left: tabs.spans().into_iter().chain(importing(app)).collect(),
        middle: if drafting(app) {
            vec![BarText {
                parts: vec![DRAFT_KEYS.to_owned()],
                style: Style::new(),
                keep_end: false,
            }]
        } else {
            prefix_hint(app).into_iter().collect()
        },
        right,
        time: time::bar_time(&clock.now.to_zoned_datetime(clock.zone.clone())),
        icons: Vec::new(),
    };
    let areas = frame::draw_bar(frame, view, area, tabs.current.index());
    tabs.take_areas(areas);
}

/// The keys after a pending prefix, in the normal mode and inside a box. Inside a box, only the
/// keys that work there show.
fn prefix_hint(app: &App) -> Option<BarText> {
    let pending = app
        .keys
        .pending()
        .filter(|_| matches!(app.mode(), Mode::Normal | Mode::Box));
    prefix::hint(keys::pairs(app.inside_box()), pending)
}

/// The note after the tabs while an import of `:import` runs, as the fetch of the Weather tab.
fn importing(app: &App) -> Option<Span<'static>> {
    app.importing
        .is_some()
        .then(|| Span::styled(" importing…", frame::note()))
}

/// The message row goes through the shared omnibox: the pick and the question of a merge, else
/// the view of `message_view`.
pub(super) fn draw_message(frame: &mut Frame<'_>, app: &App, area: Rect) {
    let inset = Rect::new(
        area.x + 1,
        area.y,
        area.width.saturating_sub(1),
        area.height,
    );
    let pick;
    let question;
    let answers;
    let labels;
    let view = if let Some(Overlay::Merge(from)) = app.overlay {
        let name = app
            .adventure_by_id(from)
            .map_or("", |from| from.name.as_str());
        pick = format!("merge \"{name}\" into: j k pick · enter · esc cancels");
        OmniboxView::Status {
            text: &pick,
            tone: Tone::Note,
            keep_end: false,
        }
    } else if let Some(Overlay::MergeAsk(ask)) = app.overlay {
        let name = |id| {
            app.adventure_by_id(id)
                .map_or("", |found| found.name.as_str())
        };
        let (from, into) = (name(ask.from), name(ask.into));
        question = merge::question(from, into, ask.both_planned, ask.overlap);
        labels = [
            format!("keep the planned track of \"{into}\""),
            format!("keep the one of \"{from}\""),
        ];
        let texts = if ask.both_planned {
            [labels[0].as_str(), labels[1].as_str()]
        } else {
            ["merge", ""]
        };
        answers = merge_answers(texts);
        let count = merge_answer_count(ask.both_planned);
        OmniboxView::Question(merge_question(
            &question,
            &answers[..count],
            ask.both_planned,
        ))
    } else {
        // The omnibox keeps one column of padding at the right.
        let hint = hint(app, usize::from(inset.width.saturating_sub(1)));
        frame::draw_omnibox(frame, inset, &message_view(app, &hint));
        return;
    };
    frame::draw_omnibox(frame, inset, &view);
}

/// `true` while the multi-line draft of the notes is open.
const fn drafting(app: &App) -> bool {
    matches!(&app.overlay, Some(Overlay::Prompt(prompt)) if prompt.kind.multi_line())
}

/// The rows of the message row at `width`: 1, or the wrapped rows of a draft.
pub(super) fn message_rows(app: &App, width: u16) -> u16 {
    if app.merging() || app.merge_asks() {
        return 1;
    }
    let hint = hint(app, usize::from(width.saturating_sub(2)));
    frame::omnibox_rows(&message_view(app, &hint), width.saturating_sub(1))
}

/// What the message row shows outside a merge, in this order: the command line, the filter, a
/// draft or a prompt with its error, a question, an error, a notice, else `hint`.
fn message_view<'a>(app: &'a App, hint: &'a str) -> OmniboxView<'a> {
    let status = |text, tone| OmniboxView::Status {
        text,
        tone,
        keep_end: false,
    };
    match &app.overlay {
        Some(Overlay::Command(line)) => line.view(),
        Some(Overlay::Filter) => OmniboxView::Typed {
            prompt: Span::raw("/"),
            field: &app.filter,
            right: None,
            cursor: true,
        },
        Some(Overlay::Prompt(prompt)) if prompt.kind.multi_line() => OmniboxView::Draft {
            prompt: prompt::label(DRAFT_PROMPT, app.status.error.as_deref()),
            field: &prompt.field,
            cursor: true,
        },
        Some(Overlay::Prompt(prompt)) => OmniboxView::Typed {
            prompt: prompt::label(prompt.kind.label(), app.status.error.as_deref()),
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
    }
}

/// The main keys of the pane with the focus and the line under the cursor. `?` shows every key.
/// On an adventure line, `g p` and `g t` join before `? help` while the row of `width` cells has
/// room, so a narrow row never cuts `? help`.
fn hint(app: &App, width: usize) -> String {
    let Some(adventure) = app.selected() else {
        return "a add an adventure · / filter · ? help".to_owned();
    };
    let status = match adventure.status {
        Status::Planned => "D done",
        Status::Done => "D planned",
    };
    let keys = match (app.inside_box(), app.focused_box()) {
        (Some(DetailBox::Pois(_)), _) => return poi_hint(app),
        (Some(inside), _) => return inside_hint(inside).to_owned(),
        (None, Some(focused)) => {
            let enter = enter_hint(focused);
            let keys = box_hint(focused);
            format!(
                "h j k l boxes{enter}{keys} · d dates · {status} · ob brouter-web · oa outdooractive"
            )
        }
        (None, None) => format!(
            "a add · R rename · d dates · e notes · {status} · x remove · ob brouter-web · oa outdooractive"
        ),
    };
    let linked = app.packing_list(adventure).is_some();
    let transport = app
        .transport(adventure.id)
        .is_some_and(|transport| transport.back.is_some());
    let transport_hint = if transport {
        TRANSPORT_HINT
    } else {
        ADD_TRANSPORT_HINT
    };
    let extras = [linked.then_some(GEAR_HINT), Some(transport_hint)];
    let mut parts: Vec<&str> = Vec::new();
    if !keys.is_empty() {
        parts.push(&keys);
    }
    for extra in extras.into_iter().flatten() {
        let length: usize = parts
            .iter()
            .chain([&extra, &HELP_HINT])
            .map(|part| part.chars().count() + SEPARATOR.chars().count())
            .sum();
        if length - SEPARATOR.chars().count() <= width {
            parts.push(extra);
        }
    }
    parts.push(HELP_HINT);
    parts.join(SEPARATOR)
}

/// The keys inside a box: Esc leaves it.
const fn inside_hint(inside: DetailBox) -> &'static str {
    match inside {
        DetailBox::Map => "h j k l pan · = - zoom · 0 fit · m layer · a areas · esc leave · ? help",
        DetailBox::Pois(_) => {
            "j k move · enter show on the map · oo osm · og google maps · r fetch again · esc leave · ? help"
        }
        DetailBox::Areas => "r fetch the areas again · za areas on the map · esc leave · ? help",
        DetailBox::Elevation => "h l move the marker 1 km · esc leave · ? help",
        _ => "a add link · e edit · x remove · J K move · enter open · esc leave · ? help",
    }
}

/// The keys inside the POIs. With the popup open, `j k` move the popup, `ow` shows only for a
/// POI with a website, and Esc closes the popup.
fn poi_hint(app: &App) -> String {
    if app
        .selected()
        .and_then(|adventure| app.focus_of(adventure.id))
        .is_none()
    {
        return inside_hint(DetailBox::Pois(PoiGroup::Water)).to_owned();
    }
    let website = app
        .cursor_poi()
        .and_then(facts::website)
        .map_or("", |_| " · ow website");
    format!("j k next POI · oo osm{website} · og google maps · esc close · ? help")
}

/// The keys of the focused box that work without `i`, with the separator before them.
const fn box_hint(focused: DetailBox) -> &'static str {
    match focused {
        DetailBox::Map => " · = - zoom · 0 fit",
        DetailBox::Pois(_) | DetailBox::Areas | DetailBox::WaterGaps => " · r fetch again",
        DetailBox::Links => " · a add link",
        _ => "",
    }
}

/// What `i` does on the focused box, with the separator before it, or nothing.
const fn enter_hint(focused: DetailBox) -> &'static str {
    match focused {
        DetailBox::Elevation => " · i marker",
        DetailBox::WaterGaps => "",
        DetailBox::Transport => " · i transport",
        DetailBox::Forecast => " · i weather",
        DetailBox::PackingList => " · i packing list",
        DetailBox::Notes | DetailBox::PostNotes => " · i e edit",
        _ => " · i enter",
    }
}

/// The parts of a hint and the line between them.
const SEPARATOR: &str = " · ";
const HELP_HINT: &str = "? help";
/// The hint of `gp`, for an adventure with a packing list.
const GEAR_HINT: &str = "g p gear";
/// The hint of `gt`, for an adventure with an outbound and a return transport.
const TRANSPORT_HINT: &str = "g t transport";
/// The hint of `gt`, for an adventure without a transport of one direction: `gt` fills its
/// search.
const ADD_TRANSPORT_HINT: &str = "g t search transport";

/// The colour of the mode block names the mode without the text, as in the Weather tab.
const fn mode_color(mode: Mode) -> Color {
    match mode {
        Mode::Normal => Color::Red,
        Mode::Filter => Color::Blue,
        Mode::Merge | Mode::Confirm => Color::Yellow,
        Mode::Pick => Color::Magenta,
        Mode::Help => Color::LightCyan,
        Mode::Edit => Color::Green,
        Mode::Command => Color::LightBlue,
        Mode::Box => Color::Cyan,
    }
}
