//! The texts of the screen: the units, the rounding, the wind, the age and the times of a place.

use jiff::civil::date as civil_date;

use super::*;

fn dropped_place(place: &str, reason: &str) -> Dropped {
    Dropped {
        id: crate::tui::weather::app::tests::place(place, None, 1.0, 2.0).id(),
        place: place.to_owned(),
        reason: reason.to_owned(),
    }
}

#[test]
fn no_dropped_place_gives_no_message() {
    assert_eq!(dropped(&[], |_| true), None);
}

#[test]
fn one_dropped_place_gives_its_name_and_its_reason() {
    let place = [dropped_place("Leipzig", "no day with a usable hour.")];
    assert_eq!(
        dropped(&place, |_| true).as_deref(),
        Some(
            "No new forecast for Leipzig: no day with a usable hour. The forecast stays as it was."
        )
    );
    // A new place has no old forecast, so nothing stays.
    assert_eq!(
        dropped(&place, |_| false).as_deref(),
        Some("No forecast for Leipzig: no day with a usable hour.")
    );
}

#[test]
fn several_dropped_places_give_one_message_with_the_count() {
    let places = [
        dropped_place("Leipzig", "no value"),
        dropped_place("Lisboa", "other"),
    ];
    assert_eq!(
        dropped(&places, |_| true).as_deref(),
        Some(
            "No new forecast for 2 places: Leipzig, Lisboa. First reason: no value. The forecasts stay as they were."
        )
    );
    assert_eq!(
        dropped(&places, |_| false).as_deref(),
        Some("No forecast for 2 places: Leipzig, Lisboa. First reason: no value.")
    );
    assert_eq!(
        dropped(&places, |one| one.place == "Leipzig").as_deref(),
        Some(
            "No new forecast for 2 places: Leipzig, Lisboa. First reason: no value. The old forecasts stay."
        )
    );
}

#[test]
fn the_current_values_without_data_have_no_text() {
    let mut current = crate::tui::weather::app::tests::forecast(1).current;
    assert_eq!(current_temperature(Some(11.2)).as_deref(), Some("+11°C"));
    assert_eq!(current_temperature(None), None);
    assert_eq!(current_wind(&current, false).as_deref(), Some("↙ 15 km/h"));
    assert_eq!(
        current_wind(&current, true).as_deref(),
        Some("↙ 15—40 km/h")
    );
    current.wind_direction = None;
    assert_eq!(current_wind(&current, true), None);
    current.weather_code = None;
    current.is_day = None;
    let (unknown, is_day) = current_condition(&current);
    assert_eq!(unknown.text, "Unknown weather");
    assert!(is_day);
}

#[test]
fn the_day_offset_counts_from_today_and_skips_the_past_and_the_end() {
    let forecast = crate::tui::weather::app::tests::forecast(7);
    let now = crate::tui::weather::app::tests::now();
    assert_eq!(
        day_offset(&forecast, now, civil_date(2026, 11, 19)),
        Some(0)
    );
    assert_eq!(
        day_offset(&forecast, now, civil_date(2026, 11, 23)),
        Some(4)
    );
    assert_eq!(day_offset(&forecast, now, civil_date(2026, 11, 26)), None);
    assert_eq!(day_offset(&forecast, now, civil_date(2026, 11, 18)), None);
    // An old cache starts two days before today.
    let later: Timestamp = "2026-11-21T10:00:00Z".parse().unwrap();
    assert_eq!(
        day_offset(&forecast, later, civil_date(2026, 11, 23)),
        Some(2)
    );
    assert_eq!(day_offset(&forecast, later, civil_date(2026, 11, 20)), None);
}

#[test]
fn a_glyph_takes_a_slot_of_two_cells() {
    assert_eq!(slot('\u{e30d}'), "\u{e30d} ");
    assert_eq!(with_glyph('\u{e30d}', "Clear sky"), "\u{e30d}  Clear sky");
}

#[test]
fn a_temperature_has_its_sign_and_no_negative_zero() {
    assert_eq!(temperature(11.4), "+11°");
    assert_eq!(temperature(0.4), "0°");
    assert_eq!(temperature(-0.4), "0°");
    assert_eq!(temperature(-3.6), "-4°");
    assert_eq!(degrees(10.5), "11");
    assert_eq!(degrees(-0.2), "0");
    assert_eq!(degrees(-8.0), "-8");
}

#[test]
fn coordinates_have_their_decimals_and_hemispheres() {
    assert_eq!(coordinates(51.33962, 12.37129, 4), "51.3396, 12.3713");
    assert_eq!(coordinates(51.33962, 12.37129, 2), "51.34, 12.37");
    assert_eq!(hemispheres(51.33962, 12.37129), "51.34°N 12.37°E");
    assert_eq!(hemispheres(-33.85, -9.14), "33.85°S 9.14°W");
}

#[test]
fn the_arrow_points_where_the_wind_goes() {
    for (from, arrow) in [
        (0, '↓'),
        (45, '↙'),
        (90, '←'),
        (135, '↖'),
        (180, '↑'),
        (225, '↗'),
        (270, '→'),
        (315, '↘'),
        (359, '↓'),
        (22, '↓'),
        (23, '↙'),
    ] {
        assert_eq!(wind_arrow(from), arrow, "{from}");
    }
    assert_eq!(wind(14.6, 45), "↙ 15 km/h");
}

#[test]
fn the_age_counts_minutes_under_an_hour() {
    let then: Timestamp = "2026-11-19T14:00:00Z".parse().unwrap();
    let after = |seconds: i64| then.checked_add(SignedDuration::from_secs(seconds));
    assert_eq!(age(then, after(30).unwrap()), "just now");
    assert_eq!(age(then, after(60).unwrap()), "1 minute ago");
    assert_eq!(age(then, after(4 * 60 + 5).unwrap()), "4 minutes ago");
    assert_eq!(age(then, after(3 * 3600).unwrap()), "3 hours ago");
    assert_eq!(age(after(60).unwrap(), then), "just now");
}

#[test]
fn a_forecast_is_old_after_three_hours() {
    let then: Timestamp = "2026-11-19T10:00:00Z".parse().unwrap();
    let later = |minutes: i64| {
        then.checked_add(SignedDuration::from_mins(minutes))
            .unwrap()
    };
    assert!(!is_old(then, later(179)));
    assert!(!is_old(then, later(180)));
    assert!(is_old(then, later(181)));
}

#[test]
fn a_fetch_error_names_the_time_of_the_forecast() {
    let then: Timestamp = "2026-11-19T14:02:00Z".parse().unwrap();
    assert_eq!(
        fetch_error("timeout", Some(then), &TimeZone::UTC),
        "Open-Meteo did not answer: timeout. The forecast is from 14:02."
    );
    assert_eq!(
        fetch_error("timeout.", None, &TimeZone::UTC),
        "Open-Meteo did not answer: timeout."
    );
}

#[test]
fn dates_and_clocks_are_english_and_local() {
    assert_eq!(date(civil_date(2026, 11, 19)), "Thu 19 Nov");
    let instant: Timestamp = "2026-11-19T06:34:00Z".parse().unwrap();
    let berlin = TimeZone::get("Europe/Berlin").unwrap();
    assert_eq!(clock(instant, &berlin), "07:34");
    assert_eq!(clock(instant, &TimeZone::UTC), "06:34");
}

#[test]
fn the_place_list_groups_the_temperatures_and_the_rain_of_today() {
    let mut day = crate::tui::weather::app::tests::forecast(1).days.remove(0);
    assert_eq!(day_temperatures(&day), "▲11 ▼8");
    assert_eq!(day_rain(&day), "3.6mm 82%");
    day.precipitation_probability_max = None;
    assert_eq!(day_rain(&day), "3.6mm", "no probability");
    day.precipitation_sum = 0.04;
    day.precipitation_probability_max = Some(30);
    assert_eq!(day_rain(&day), "0.0mm", "a dry day shows no probability");
    day.temperature_min = -0.4;
    assert_eq!(day_temperatures(&day), "▲11 ▼0");
}

#[test]
fn a_rain_amount_of_the_scale_drops_the_decimal_of_whole_millimetres() {
    assert_eq!(millimetres(4.0), "4 mm");
    assert_eq!(millimetres(0.5), "0.5 mm");
    assert_eq!(millimetres(12.0), "12 mm");
}

#[test]
fn the_header_rain_has_a_space_and_the_probability_only_when_it_rains() {
    let mut day = crate::tui::weather::app::tests::forecast(1).days.remove(0);
    assert_eq!(header_rain(&day), "3.6 mm 82%");
    day.precipitation_sum = 0.04;
    assert_eq!(header_rain(&day), "0.0 mm");
    day.precipitation_sum = 0.1;
    assert_eq!(header_rain(&day), "0.1 mm 82%");
}

#[test]
fn the_wind_is_a_range_up_to_the_gusts_when_open_meteo_sends_them() {
    assert_eq!(wind_with_gusts(15.2, 45, Some(39.6)), "↙ 15—40 km/h");
    assert_eq!(wind_with_gusts(15.2, 45, None), "↙ 15 km/h");
    assert_eq!(wind_with_gusts(15.2, 45, Some(15.4)), "↙ 15 km/h");
    assert_eq!(wind_with_gusts(15.2, 45, Some(10.0)), "↙ 15 km/h");
    let mut day = crate::tui::weather::app::tests::forecast(1).days.remove(0);
    assert_eq!(day_wind(&day), "↙ 23—45 km/h");
    day.wind_gusts_max = None;
    assert_eq!(day_wind(&day), "↙ 23 km/h");
}

#[test]
fn the_new_values_have_their_units() {
    assert_eq!(uv_index(4.6), "UV 5");
    assert_eq!(uv_index(0.45), "UV 0");
    assert_eq!(sunshine(22_320.0), "6.2 h sun");
    assert_eq!(sunshine(0.0), "0.0 h sun");
    assert_eq!(snowfall(2.63), "2.6 cm snow");
    assert_eq!(snow_depth(12.4), "snow depth 12 cm");
    assert_eq!(freezing_level(1400.0), "0 °C at 1400 m");
}

#[test]
fn snow_shows_from_a_tenth_of_a_centimetre() {
    assert!(has_snow(0.1));
    assert!(has_snow(0.05));
    assert!(!has_snow(0.04));
    assert!(!has_snow(0.0));
    assert!(has_snow_depth(0.5));
    assert_eq!(snow_depth(0.5), "snow depth 1 cm");
    assert!(!has_snow_depth(0.3), "a thin cover would read 0 cm");
}
