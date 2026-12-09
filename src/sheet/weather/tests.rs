use std::collections::{BTreeMap, BTreeSet};

use super::*;
use crate::{
    sheet::{layout::Text, pdf},
    tui::weather::app::tests::{forecast, now, place},
};

/// The advance of Menlo.
const ADVANCE: f64 = 0.6;

/// Leipzig, with the forecast of the tests from 19 November 2026.
fn leipzig() -> Place {
    place("Leipzig", Some("Saxony"), 51.34, 12.37)
}

/// The texts of `page`.
fn texts(page: &Page) -> Vec<&Text> {
    page.marks
        .iter()
        .filter_map(|mark| match mark {
            Mark::Text(text) => Some(text),
            _ => None,
        })
        .collect()
}

/// The headings of the days with their places: the bold texts that start with a weekday.
fn headings(page: &Page) -> Vec<(String, f64, f64)> {
    texts(page)
        .into_iter()
        .filter(|text| text.bold && (text.size - ROW_PT).abs() < 1e-9)
        .filter(|text| text.string.len() > 3 && text.string.chars().nth(3) == Some(' '))
        .filter(|text| !text.string.contains('/'))
        .map(|text| (text.string.clone(), text.x, text.y))
        .collect()
}

#[test]
fn the_page_holds_twelve_days_from_today_in_three_rows_of_four() {
    let forecast = forecast(16);
    let page = page(&leipzig(), Some(&forecast), now(), ADVANCE).unwrap();
    let headings = headings(&page);
    assert_eq!(headings.len(), DAYS);
    assert_eq!(headings[0].0, "Thu 19 Nov");
    assert_eq!(headings[11].0, "Mon 30 Nov");
    let columns: BTreeSet<_> = headings.iter().map(|day| day.1.to_bits()).collect();
    let rows: BTreeSet<_> = headings.iter().map(|day| day.2.to_bits()).collect();
    assert_eq!((columns.len(), rows.len()), (4, 3));
    // The days read from left to right, then from top to bottom.
    assert!(headings[3].1 > headings[0].1 && headings[4].2 > headings[3].2);
    // Each day has its icon, and the boxes stay inside the content box of the page.
    let icons = page
        .marks
        .iter()
        .filter(|mark| matches!(mark, Mark::Picture { .. }))
        .count();
    assert_eq!(icons, DAYS);
    for text in texts(&page) {
        assert!(text.y <= MARGIN_MM + PAGE_MM + 1e-6, "{text:?}");
        let width = f64::from(u32::try_from(text.string.chars().count()).unwrap())
            * ADVANCE
            * text.size
            * 25.4
            / 72.0;
        assert!(
            text.x + width <= MARGIN_MM + MAP_WIDTH_MM + 1e-6,
            "{text:?}"
        );
    }
}

#[test]
fn the_head_names_the_place_its_country_and_the_time_of_the_forecast() {
    let forecast = forecast(16);
    let page = page(&leipzig(), Some(&forecast), now(), ADVANCE).unwrap();
    let texts = texts(&page);
    assert_eq!(texts[0].string, "Leipzig, Saxony");
    assert_eq!(
        texts[1].string,
        "Germany · 51.3400, 12.3700 · 111 m · forecast of Thu 19 Nov 15:00"
    );
}

#[test]
fn every_day_shares_one_temperature_scale_and_one_rain_scale() {
    let forecast = forecast(16);
    let page = page(&leipzig(), Some(&forecast), now(), ADVANCE).unwrap();
    let mut labels: BTreeMap<String, usize> = BTreeMap::new();
    for text in texts(&page) {
        if (text.size - SMALL_PT).abs() < 1e-9
            && (text.string.ends_with('°') || text.string.ends_with("mm"))
        {
            *labels.entry(text.string.clone()).or_default() += 1;
        }
    }
    assert!(labels.len() > 3, "{labels:?}");
    assert!(labels.values().all(|&count| count == DAYS), "{labels:?}");
    // The first day is the warmest and the last day the coldest: the scale spans both.
    let scale = scale(&forecast.days[..DAYS]);
    assert!(scale.temperature.highest >= forecast.days[0].temperature_max + 1.0);
    assert!(scale.temperature.lowest <= forecast.days[11].temperature_min - 1.0);
    assert!(labels.contains_key(&format::temperature(scale.temperature.highest)));
    assert!(labels.contains_key("1mm"), "{labels:?}");
}

#[test]
fn a_shorter_forecast_fills_fewer_days() {
    let forecast = forecast(5);
    let page = page(&leipzig(), Some(&forecast), now(), ADVANCE).unwrap();
    assert_eq!(headings(&page).len(), 5);
}

#[test]
fn no_forecast_or_an_old_forecast_is_an_error() {
    let error = page(&leipzig(), None, now(), ADVANCE).unwrap_err();
    assert_eq!(
        error.to_string(),
        "No forecast for Leipzig, Saxony: r fetches it."
    );
    let forecast = forecast(3);
    let later = "2026-12-09T12:00:00Z".parse().unwrap();
    let error = page(&leipzig(), Some(&forecast), later, ADVANCE).unwrap_err();
    assert!(error.to_string().contains("ends before today"), "{error}");
}

#[test]
fn the_wind_shows_the_gusts_only_when_they_are_higher() {
    let mut day = forecast(1).days.remove(0);
    day.wind_speed_max = 15.2;
    day.wind_gusts_max = Some(39.6);
    assert_eq!(wind(&day), "wind 15–40 km/h");
    day.wind_gusts_max = Some(15.0);
    assert_eq!(wind(&day), "wind 15 km/h");
    day.wind_gusts_max = None;
    assert_eq!(wind(&day), "wind 15 km/h");
}

#[test]
fn the_sun_gives_the_times_or_the_polar_day_and_night() {
    let berlin = TimeZone::get("Europe/Berlin").unwrap();
    let mut day = forecast(1).days.remove(0);
    let text = sun(&day, (51.34, 12.37), &berlin);
    assert!(text.starts_with("sun 07:"), "{text}");
    assert_eq!(sun(&day, (80.0, 15.0), &berlin), "polar night");
    day.date = jiff::civil::date(2026, 6, 21);
    assert_eq!(sun(&day, (80.0, 15.0), &berlin), "polar day");
}

#[test]
fn icons_are_pngs_at_the_index_of_their_weather_code() {
    let forecast = forecast(16);
    let page = page(&leipzig(), Some(&forecast), now(), ADVANCE).unwrap();
    let icons = icons(&page);
    assert_eq!(icons.len(), 81);
    for code in [0, 3, 61, 80] {
        let png = icons[code].as_ref().unwrap();
        assert!(png.starts_with(b"\x89PNG"), "{code}");
    }
    assert_eq!(icons.iter().flatten().count(), 4);
}

#[test]
fn write_weather_puts_the_pdf_into_the_directory() {
    if pdf::tests::menlo().is_none() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let forecast = forecast(16);
    let sheets = dir.path().join("sheets");
    let path = crate::sheet::write_weather(&leipzig(), Some(&forecast), now(), &sheets).unwrap();
    let name = format!("weather-{}-leipzig-saxony.pdf", leipzig().id());
    assert_eq!(path, sheets.join(name));
    let pdf = std::fs::read(&path).unwrap();
    assert!(pdf.starts_with(b"%PDF"));
    assert_eq!(pdf::tests::page_count(&pdf), 1);
}
