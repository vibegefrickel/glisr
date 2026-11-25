//! The weather pane: the header from `header/`, the rule under it, and one band of days from
//! `bands/` below the rule. A search of `a` shows its results in the pane instead.

use jiff::Timestamp;
use ratatui::{Frame, layout::Rect, style::Style, text::Span, widgets::Paragraph};
use tuilibr::cells;

use crate::{
    model::Place,
    tui::pictures::PictureCache,
    tui::weather::{
        app::{App, Search},
        draw::{
            bands::{self, BandView, Scale},
            header,
        },
        format,
        frame::{self, spread, truncate_width},
    },
};

/// The box title stays `Weather`, because the header names the place. A search of `a` names
/// its query.
pub(super) fn title(app: &App) -> String {
    app.search.as_ref().map_or_else(
        || "Weather".to_owned(),
        |search| format!("Add: {}", search.query),
    )
}

/// The title of the place with its country, and `★` for a starred place: `★ Leipzig, Saxony ·
/// Germany`.
pub(super) fn place_title(place: &Place) -> String {
    let star = if place.starred { "★ " } else { "" };
    let country = place
        .country
        .as_deref()
        .filter(|country| !country.is_empty())
        .map_or_else(String::new, |country| format!(" · {country}"));
    format!("{star}{}{country}", place.title())
}

/// Draws the pane. Returns the row of the rule under the header, if the pane has room for it.
/// The text keeps one column away from the sides, and the rule spans the whole pane.
pub(super) fn draw_weather(
    frame: &mut Frame<'_>,
    app: &mut App,
    pictures: &mut PictureCache,
    area: Rect,
    now: Timestamp,
) -> Option<u16> {
    let text_area = Rect {
        x: area.x.saturating_add(1).min(area.right()),
        width: area.width.saturating_sub(2),
        ..area
    };
    if app.search.is_some() {
        app.bands_hidden();
        if let Some(search) = &app.search {
            draw_results(frame, search, text_area);
        }
        return None;
    }
    let Some(place) = app.selected_place().cloned() else {
        app.bands_hidden();
        note(
            frame,
            text_area,
            "No places yet. Press a to add a place by its name or its coordinates.",
        );
        return None;
    };
    let header = header::draw_header(frame, app, &place, pictures, area, now);
    let Some(below) = header else {
        app.bands_hidden();
        return None;
    };
    let body = Rect {
        y: below.y,
        height: below.height,
        ..text_area
    };
    draw_band_of(frame, app, &place, body, now);
    Some(below.y - 1)
}

/// The results of the search of `a`: a hint row, then one row for each hit. The selected hit
/// takes the selection style, and the list scrolls to keep it on the screen.
fn draw_results(frame: &mut Frame<'_>, search: &Search, area: Rect) {
    let Some(hits) = &search.hits else {
        note(frame, area, &format!("Searching for {}…", search.query));
        return;
    };
    note(frame, area, "j k select · enter adds · esc cancels");
    let height = usize::from(area.height.saturating_sub(1));
    let first = (search.cursor + 1).saturating_sub(height);
    let width = usize::from(area.width);
    for (offset, (index, hit)) in hits.iter().enumerate().skip(first).take(height).enumerate() {
        let selected = index == search.cursor;
        let (style, coordinates) = if selected {
            (frame::selection(), Style::new())
        } else {
            (Style::new(), frame::note())
        };
        let line = spread(
            vec![Span::raw(hit.description())],
            vec![Span::styled(hit.coordinates(), coordinates)],
            width,
        );
        frame.render_widget(
            Paragraph::new(line).style(style),
            Rect {
                y: area.y + 1 + cells::to_u16(offset),
                height: 1,
                ..area
            },
        );
    }
}

/// The band on the screen, or a note before the first forecast and after its last day. A pane
/// too narrow for 3 days shows fewer days in each band.
fn draw_band_of(frame: &mut Frame<'_>, app: &mut App, place: &Place, body: Rect, now: Timestamp) {
    let Some((today, total)) = app.forecast(place).map(|forecast| {
        let today = format::today_index(forecast, now);
        (today, forecast.days.len().saturating_sub(today))
    }) else {
        app.bands_hidden();
        note(frame, body, "No forecast yet.");
        return;
    };
    if total == 0 {
        app.bands_hidden();
        note(
            frame,
            body,
            "The forecast ends before today. Press r to fetch it again.",
        );
        return;
    }
    let band_days = bands::days_per_band(body.width, total);
    app.bands_drawn(total, band_days);
    let days = app.band_range();
    let Some(forecast) = app.forecast(place) else {
        return;
    };
    let view = BandView {
        forecast,
        days: today + days.start..today + days.end,
        band_days,
        scale: Scale::of(forecast),
        now: now.to_zoned_datetime(format::zone(forecast)).datetime(),
    };
    bands::draw_band(frame, &view, body);
}

/// A dim note in the first row of `area`.
fn note(frame: &mut Frame<'_>, area: Rect, text: &str) {
    if area.is_empty() {
        return;
    }
    frame.render_widget(
        Paragraph::new(truncate_width(text, usize::from(area.width))).style(frame::note()),
        Rect { height: 1, ..area },
    );
}

#[cfg(test)]
mod tests {
    use jiff::tz::TimeZone;
    use ratatui::{Terminal, backend::TestBackend};
    use tuilibr::terminal::start::Start;

    use crate::{
        geo::search::Hit,
        tui::pictures::PictureCache,
        tui::weather::{
            app::{
                App, Search,
                tests::{app_with_forecasts, now},
            },
            draw::{Clock, draw},
            frame::buffer,
            keys::Action,
        },
    };

    fn hit(name: &str, latitude: f64) -> Hit {
        Hit {
            name: name.to_owned(),
            region: Some("Example Region".to_owned()),
            country: Some("Germany".to_owned()),
            country_code: None,
            latitude,
            longitude: 9.882,
            timezone: None,
        }
    }

    fn screen(app: &mut App, width: u16, height: u16) -> String {
        let clock = Clock {
            now: now(),
            zone: TimeZone::get("Europe/Berlin").unwrap(),
        };
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        let mut pictures = PictureCache::new(Start::without_kitty(), true);
        terminal
            .draw(|frame| {
                draw(
                    frame,
                    app,
                    &mut pictures,
                    &clock,
                    &mut crate::tui::tabs::TabBar::default(),
                );
            })
            .unwrap();
        buffer::text(terminal.backend().buffer())
    }

    fn searching(hits: Option<Vec<Hit>>, cursor: usize) -> App {
        let mut app = app_with_forecasts();
        app.apply(Action::Add);
        app.search = Some(Search {
            query: "Talheim".to_owned(),
            hits,
            cursor,
        });
        app
    }

    #[test]
    fn the_results_show_the_name_the_region_the_country_and_the_coordinates() {
        let mut app = searching(Some(vec![hit("Talheim", 48.771), hit("Talheim", 48.1)]), 1);
        let text = screen(&mut app, 120, 26);
        assert!(text.contains("Add: Talheim"), "{text}");
        assert!(
            text.contains("j k select · enter adds · esc cancels"),
            "{text}"
        );
        assert!(text.contains("Talheim, Example Region, Germany"), "{text}");
        assert!(text.contains("48.7710, 9.8820"), "{text}");
        assert!(text.contains("48.1000, 9.8820"), "{text}");
        assert!(!text.contains("updated"), "the header gives way: {text}");
    }

    #[test]
    fn a_search_that_runs_shows_a_note() {
        let mut app = searching(None, 0);
        let text = screen(&mut app, 120, 26);
        assert!(text.contains("Searching for Talheim…"), "{text}");
    }

    #[test]
    fn a_long_list_scrolls_to_the_selected_result() {
        let hits: Vec<Hit> = (0..8)
            .map(|n| hit(&format!("Dorf{n}"), 40.0 + f64::from(n)))
            .collect();
        let mut app = searching(Some(hits), 7);
        // 10 rows leave about 5 rows for the results.
        let text = screen(&mut app, 80, 10);
        assert!(text.contains("Dorf7"), "{text}");
        assert!(!text.contains("Dorf0"), "{text}");
    }

    #[test]
    fn a_pane_without_room_draws_no_results() {
        let mut app = searching(Some(vec![hit("Talheim", 48.771)]), 0);
        screen(&mut app, 80, 3);
    }
}
