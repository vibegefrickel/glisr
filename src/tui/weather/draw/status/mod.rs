//! The two bottom rows. The status bar works as the status line of vim: the mode block at the
//! left, the current weather of the selected place in the middle, and at the right the name of
//! the place, the day range and the clock of the system. Under it, the message
//! row shows the filter input, the `add:` field, a question, an error or a notice. In the mode
//! `NORMAL` without a notice, it stays empty.

#[cfg(test)]
mod tests;

use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Style},
    text::Span,
};
use tuilibr::time;

use crate::{
    model::Forecast,
    tui::prefix,
    tui::weather::{
        app::{App, Mode, Overlay, remove_question},
        draw::Clock,
        format,
        frame::{self, BarText, BarView, ModeView, OmniboxView, Tone, truncate_width},
        keys::PREFIXES,
        tabs::TabBar,
    },
};

/// How many cells of the place name the right edge shows.
const NAME_CELLS: usize = 30;
/// `weather-humidity`.
const HUMIDITY: char = '\u{e373}';

/// The bar, left to right: the mode block, the current weather centered in the free room, the
/// right groups. If the weather does not fit whole, it drops its last parts first.
pub(super) fn draw_bar(
    frame: &mut Frame<'_>,
    app: &App,
    area: Rect,
    clock: &Clock,
    tabs: &mut TabBar,
) {
    let mode = app.mode();
    let forecast = app.selected_forecast();
    let view = BarView {
        mode: ModeView {
            name: mode.name().to_owned(),
            short_name: mode.letter().to_string(),
            color: mode_color(mode),
        },
        left: tabs.spans().into_iter().chain(fetching(app)).collect(),
        middle: vec![prefix_hint(app).unwrap_or_else(|| BarText {
            parts: forecast.map_or_else(Vec::new, current_weather),
            style: Style::new(),
            keep_end: false,
        })],
        right: right_groups(app),
        time: time::bar_time(&clock.now.to_zoned_datetime(clock.zone.clone())),
        icons: Vec::new(),
    };
    let areas = frame::draw_bar(frame, view, area, tabs.current.index());
    tabs.take_areas(areas);
}

/// The keys after a pending prefix, only in the normal mode.
fn prefix_hint(app: &App) -> Option<BarText> {
    (app.mode() == Mode::Normal)
        .then(|| prefix::hint(&PREFIXES, app.keys.pending()))
        .flatten()
}

/// The note of a running fetch, after the tabs.
fn fetching(app: &App) -> Option<Span<'static>> {
    app.fetching
        .then(|| Span::styled(" fetching…", frame::note()))
}

/// The message row goes through the shared omnibox. It shows the command line, the typed
/// filter, the error in red or a notice. The sun row sits in the header.
pub(super) fn draw_message(frame: &mut Frame<'_>, app: &App, area: Rect) {
    let inset = Rect::new(
        area.x + 1,
        area.y,
        area.width.saturating_sub(1),
        area.height,
    );
    let question = app.remove_text();
    let view = if let Some(Overlay::Command(line)) = &app.overlay {
        line.view()
    } else if app.filtering() {
        OmniboxView::Typed {
            prompt: Span::raw("/"),
            field: &app.filter,
            right: None,
            cursor: true,
        }
    } else if app.overlay == Some(Overlay::Add) {
        OmniboxView::Typed {
            prompt: Span::raw("add: "),
            field: &app.input,
            right: None,
            cursor: app.search.is_none(),
        }
    } else if app.overlay == Some(Overlay::Rename) {
        OmniboxView::Typed {
            prompt: Span::raw("rename: "),
            field: &app.input,
            right: None,
            cursor: true,
        }
    } else if app.overlay == Some(Overlay::Confirm) {
        OmniboxView::Question(remove_question(&question))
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

/// The color of the mode block names the mode without the text, as in youtr.
const fn mode_color(mode: Mode) -> Color {
    match mode {
        Mode::Normal => Color::Red,
        Mode::Filter => Color::Blue,
        Mode::Add | Mode::Rename => Color::Green,
        Mode::Confirm => Color::Yellow,
        Mode::Help => Color::LightCyan,
        Mode::Command => Color::LightBlue,
    }
}

/// The parts of the current weather. The last parts give way first:
/// `<icon>  Light rain`, `+11°C`, `feels like +8°C`, `<icon>  78%`, `↙ 15 km/h`.
fn current_weather(forecast: &Forecast) -> Vec<String> {
    let current = &forecast.current;
    let (weather, is_day) = format::current_condition(current);
    let mut parts = Vec::with_capacity(5);
    parts.extend(
        current
            .weather_code
            .map(|_| format::with_glyph(weather.glyph(is_day), weather.text)),
    );
    parts.extend(format::current_temperature(current.temperature));
    parts.extend(
        format::current_temperature(current.felt_temperature)
            .map(|felt| format!("feels like {felt}")),
    );
    parts.extend(
        current
            .humidity
            .map(|humidity| format::with_glyph(HUMIDITY, &format!("{humidity}%"))),
    );
    parts.extend(format::current_wind(current, false));
    parts
}

/// The right edge: the name of the place and the day range.
fn right_groups(app: &App) -> Vec<String> {
    let Some(place) = app.selected_place() else {
        return Vec::new();
    };
    let mut groups = vec![truncate_width(&place.short_name(), NAME_CELLS)];
    let days = app.band_range();
    if !days.is_empty() {
        groups.push(format!(
            "days {}–{} of {}",
            days.start + 1,
            days.end,
            app.days_total
        ));
    }
    groups
}
