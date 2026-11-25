//! The sun row, the 4th row of the header: dawn, sunrise, solar noon, sunset, dusk and the moon
//! phase of today, in the local time of the place.

use jiff::{Timestamp, tz::TimeZone};

use crate::{
    model::Place,
    sky::{self, Polar, moon_phase, sun_times},
    tui::weather::format,
};

/// `weather-sunrise`.
const SUNRISE: char = '\u{e34c}';
/// `weather-sunset`.
const SUNSET: char = '\u{e34d}';

/// The parts of the row for the day of `now` in `zone`: `Dawn 06:55`, `<sunrise>  07:34`,
/// `Zenith 11:56`, `<sunset>  16:17`, `Dusk 16:56`, `<moon>  First quarter`. A polar day shows
/// `no sunset`, a polar night `no sunrise`.
pub(super) fn sun_parts(place: &Place, zone: &TimeZone, now: Timestamp) -> Vec<String> {
    let today = now.to_zoned_datetime(zone.clone()).date();
    let date = sky::Date::new(
        i32::from(today.year()),
        today.month().unsigned_abs(),
        today.day().unsigned_abs(),
    );
    let sun = sun_times(date, place.latitude, place.longitude);
    // The nearest minute: 06:54:50 reads 06:55, as in the report of wttr.in.
    let time = |seconds: i64| {
        Timestamp::from_second(seconds + 30).map_or_else(
            |_| "--:--".to_owned(),
            |instant| format::clock(instant, zone),
        )
    };
    let mut parts = Vec::with_capacity(7);
    if let Some(dawn) = sun.dawn {
        parts.push(format!("Dawn {}", time(dawn)));
    }
    match (sun.sunrise, sun.polar) {
        (Some(sunrise), _) => parts.push(format::with_glyph(SUNRISE, &time(sunrise))),
        (None, Some(Polar::Night)) => parts.push("no sunrise".to_owned()),
        (None, _) => {}
    }
    parts.push(format!("Zenith {}", time(sun.solar_noon)));
    match (sun.sunset, sun.polar) {
        (Some(sunset), _) => parts.push(format::with_glyph(SUNSET, &time(sunset))),
        (None, Some(Polar::Day)) => parts.push("no sunset".to_owned()),
        (None, _) => {}
    }
    if let Some(dusk) = sun.dusk {
        parts.push(format!("Dusk {}", time(dusk)));
    }
    let phase = moon_phase(now.as_second());
    parts.push(format::with_glyph(phase.glyph(), phase.name()));
    parts
}

/// The glyph slot of the moon phase of `now`, for a row without room for the name.
pub(super) fn moon_glyph(now: Timestamp) -> String {
    format::slot(moon_phase(now.as_second()).glyph())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sun_row(place: &Place, zone: &TimeZone, now: Timestamp) -> String {
        sun_parts(place, zone, now).join(" · ")
    }

    fn place(latitude: f64, longitude: f64) -> Place {
        Place {
            latitude,
            longitude,
            name: None,
            country: None,
            starred: false,
        }
    }

    fn noon(date: &str) -> Timestamp {
        format!("{date}T11:00:00Z").parse().unwrap()
    }

    #[test]
    fn a_day_in_leipzig_has_every_time_in_the_local_zone() {
        let berlin = TimeZone::get("Europe/Berlin").unwrap();
        let row = sun_row(&place(51.3392, 12.3811), &berlin, noon("2026-11-19"));
        assert_eq!(
            row,
            "Dawn 06:55 · \u{e34c}  07:34 · Zenith 11:56 · \u{e34d}  16:17 · Dusk 16:56 · \
             \u{e397}  Waxing gibbous"
        );
    }

    #[test]
    fn a_polar_night_has_no_sunrise() {
        let oslo = TimeZone::get("Europe/Oslo").unwrap();
        let row = sun_row(&place(69.6496, 18.9551), &oslo, noon("2026-12-21"));
        assert!(row.contains("no sunrise"), "{row}");
        assert!(!row.contains('\u{e34c}'), "{row}");
        assert!(!row.contains('\u{e34d}'), "{row}");
        assert!(row.contains("Zenith "), "{row}");
        assert!(row.contains("Dawn ") && row.contains("Dusk "), "{row}");
    }

    #[test]
    fn a_polar_day_has_no_sunset_and_no_twilight() {
        let oslo = TimeZone::get("Europe/Oslo").unwrap();
        let row = sun_row(&place(69.6496, 18.9551), &oslo, noon("2026-06-21"));
        assert!(row.starts_with("Zenith "), "{row}");
        assert!(row.contains("no sunset"), "{row}");
        assert!(!row.contains("Dawn") && !row.contains("Dusk"), "{row}");
        assert!(!row.contains("no sunrise"), "{row}");
    }
}
