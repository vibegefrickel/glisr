//! The texts of the header rows and the cut of a narrow row.

use super::{rows::*, *};
use crate::{
    model::{Current, Forecast},
    tui::weather::app::tests::{forecast, now, place},
};

fn leipzig() -> Place {
    place("Leipzig", Some("Saxony"), 51.3396, 12.3713)
}

fn texts(row: &Row) -> Vec<&str> {
    row.parts.iter().map(String::as_str).collect()
}

fn line_text(line: &Line<'_>) -> String {
    line.spans
        .iter()
        .map(|span| span.content.as_ref())
        .collect()
}

#[test]
fn the_second_row_has_the_current_weather_with_the_clouds_and_the_gusts() {
    let rows = full_rows(&leipzig(), &forecast(3), now());
    assert_eq!(
        texts(&rows[1]),
        [
            "Slight rain",
            "+11°C",
            "feels like +8°C",
            "↙ 15—40 km/h",
            "78% humidity",
            "90% clouds",
        ]
    );
    assert!(!rows[1].bold_first);
}

#[test]
fn the_first_row_has_the_place_and_the_age() {
    let rows = full_rows(&leipzig(), &forecast(3), now());
    assert_eq!(
        texts(&rows[0]),
        [
            "Leipzig, Saxony · Germany",
            "51.34°N 12.37°E",
            "111 m",
            "updated 4 minutes ago"
        ]
    );
}

#[test]
fn the_third_row_has_the_values_of_today() {
    let rows = full_rows(&leipzig(), &forecast(3), now());
    assert_eq!(
        texts(&rows[2]),
        ["3.6 mm 82%", "UV 2", "6.2 h sun", "0 °C at 1400 m"]
    );
    assert!(!rows[2].bold_first);
}

#[test]
fn the_first_row_starts_with_the_bold_title() {
    let rows = full_rows(&leipzig(), &forecast(3), now());
    assert!(!rows[1].bold_first);
    assert_eq!(rows[1].parts[0], "Slight rain");
    assert_eq!(rows[0].parts[0], "Leipzig, Saxony · Germany");
    assert!(rows[0].bold_first);
    let line = rows[0].line(200);
    assert_eq!(line.spans[0].content, "Leipzig, Saxony · Germany");
    assert!(line.spans[0].style.add_modifier.contains(Modifier::BOLD));
    assert!(line_text(&line).starts_with("Leipzig, Saxony · Germany · 51.34°N 12.37°E · 111 m"));
    assert_eq!(
        texts(&rows[2]),
        ["3.6 mm 82%", "UV 2", "6.2 h sun", "0 °C at 1400 m"]
    );
    assert!(!rows[2].bold_first);
}

#[test]
fn a_dry_day_shows_the_rain_without_a_probability() {
    let mut dry = forecast(3);
    dry.days[0].precipitation_sum = 0.0;
    let rows = full_rows(&leipzig(), &dry, now());
    assert_eq!(rows[2].parts[0], "0.0 mm");
}

#[test]
fn snow_shows_its_sum_and_its_depth_only_when_there_is_snow() {
    let mut snowy = forecast(3);
    snowy.days[0].snowfall_sum = Some(2.63);
    snowy.current.snow_depth = Some(12.0);
    let rows = full_rows(&leipzig(), &snowy, now());
    assert_eq!(
        texts(&rows[2])[..3],
        ["3.6 mm 82%", "2.6 cm snow", "snow depth 12 cm"]
    );
    snowy.days[0].snowfall_sum = Some(0.0);
    snowy.current.snow_depth = Some(0.0);
    let rows = full_rows(&leipzig(), &snowy, now());
    assert!(!rows[2].parts.iter().any(|part| part.contains("snow")));
}

#[test]
fn a_thin_snow_cover_shows_no_depth_of_0_cm() {
    let mut thin = forecast(3);
    // Open-Meteo sends 0.003 m, which the parse turns into 0.3 cm.
    thin.current.snow_depth = Some(0.3);
    let rows = full_rows(&leipzig(), &thin, now());
    assert!(!rows[2].parts.iter().any(|part| part.contains("depth")));
    thin.current.snow_depth = Some(0.5);
    let rows = full_rows(&leipzig(), &thin, now());
    assert!(rows[2].parts.contains(&"snow depth 1 cm".to_owned()));
}

/// The current weather without any value.
fn without_current_values() -> Forecast {
    let mut empty = forecast(3);
    let time = empty.current.time;
    empty.current = Current {
        time,
        temperature: None,
        felt_temperature: None,
        humidity: None,
        weather_code: None,
        is_day: None,
        wind_speed: None,
        wind_direction: None,
        wind_gusts: None,
        cloud_cover: None,
        snow_depth: None,
        freezing_level: None,
        precipitation: None,
    };
    empty
}

#[test]
fn a_current_weather_without_values_has_no_parts() {
    let rows = full_rows(&leipzig(), &without_current_values(), now());
    assert!(rows[1].parts.is_empty(), "{:?}", rows[1].parts);
    let short = short_row(&leipzig(), Some(&without_current_values()), now());
    assert!(!short.parts.iter().any(|part| part.contains("km/h")));
    assert!(!short.parts.iter().any(|part| part.contains('°')));
}

/// A forecast without any of the optional values of Open-Meteo.
fn without_new_values() -> Forecast {
    let mut sparse = forecast(3);
    sparse.current.wind_gusts = None;
    sparse.current.cloud_cover = None;
    sparse.current.freezing_level = None;
    for day in &mut sparse.days {
        day.uv_index_max = None;
        day.sunshine_duration = None;
        day.snowfall_sum = None;
    }
    sparse
}

#[test]
fn a_missing_value_drops_its_part() {
    let rows = full_rows(&leipzig(), &without_new_values(), now());
    assert_eq!(rows[1].parts[3], "↙ 15 km/h");
    assert!(!rows[1].parts.iter().any(|part| part.contains("clouds")));
    assert_eq!(texts(&rows[2]), ["3.6 mm 82%"]);
}

#[test]
fn a_forecast_without_today_has_no_rain_part() {
    let mut old = forecast(3);
    old.days.clear();
    let rows = full_rows(&leipzig(), &old, now());
    assert_eq!(texts(&rows[2]), ["0 °C at 1400 m"]);
}

#[test]
fn the_fourth_row_is_the_sun_row() {
    let rows = full_rows(&leipzig(), &forecast(3), now());
    let sun = texts(&rows[3]);
    assert_eq!(sun.len(), 6, "{sun:?}");
    assert_eq!(sun[0], "Dawn 06:55");
    assert_eq!(sun[1], "\u{e34c}  07:34");
    assert_eq!(sun[2], "Zenith 11:56");
    assert_eq!(sun[4], "Dusk 16:56");
    assert!(sun[5].ends_with("Waxing gibbous"), "{sun:?}");
}

#[test]
fn the_short_row_has_the_most_important_values() {
    let row = short_row(&leipzig(), Some(&forecast(3)), now());
    assert_eq!(
        texts(&row),
        [
            "Slight rain",
            "+11°C",
            "3.6 mm 82%",
            "↙ 15—40 km/h",
            "updated 4 minutes ago",
        ]
    );
    let row = short_row(&leipzig(), None, now());
    assert_eq!(texts(&row), ["51.34°N 12.37°E", "no forecast yet"]);
}

#[test]
fn a_narrow_row_drops_whole_parts_from_the_end_first() {
    let row = Row::plain(vec![
        "Slight rain".into(),
        "+11°C".into(),
        "78% humidity".into(),
    ]);
    assert_eq!(
        line_text(&row.line(40)),
        "Slight rain · +11°C · 78% humidity"
    );
    assert_eq!(line_text(&row.line(33)), "Slight rain · +11°C");
    assert_eq!(line_text(&row.line(19)), "Slight rain · +11°C");
    assert_eq!(line_text(&row.line(18)), "Slight rain");
    assert_eq!(line_text(&row.line(8)), "Slight…");
    assert_eq!(line_text(&row.line(0)), "");
}

#[test]
fn a_cut_title_stays_bold_up_to_its_end() {
    let row = Row {
        bold_first: true,
        ..Row::plain(vec!["Leipzig, Saxony".into(), "3.6 mm".into()])
    };
    let line = row.line(10);
    assert_eq!(line_text(&line), "Leipzig,…");
    assert_eq!(line.spans[0].content, "Leipzig,…");
    assert!(line.spans[1].content.is_empty());
}

#[test]
fn a_narrow_sun_row_keeps_the_glyph_of_the_moon_before_it_drops_a_part() {
    let rows = full_rows(&leipzig(), &forecast(3), now());
    let sun = &rows[3];
    let full = sun.parts.join(SEPARATOR);
    let width = display_width(&full);
    assert_eq!(line_text(&sun.line(width)), full);
    let short = line_text(&sun.line(width - 1));
    // The glyph keeps its slot of 2 cells, so the next text never starts in its second cell.
    assert!(short.ends_with("Dusk 16:56 · \u{e397} "), "{short}");
    let shorter = line_text(&sun.line(display_width(&short) - 1));
    assert!(shorter.ends_with("Dusk 16:56"), "{shorter}");
}

#[test]
fn a_row_without_parts_is_empty() {
    assert_eq!(line_text(&Row::plain(Vec::new()).line(20)), "");
}
