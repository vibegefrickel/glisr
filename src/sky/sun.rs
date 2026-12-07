//! The sun times of a local day, from the NOAA solar equations.

use jiff::{Timestamp, civil::Date, tz::TimeZone};
use tuilibr::cells;

use super::midnight_unix;

/// The zenith angle of the sun at sunrise and sunset, in degrees. The altitude is -0.833°.
const SUNRISE_ZENITH: f64 = 90.833;
/// The zenith angle of dawn and dusk. The civil twilight is 96.0°. The value 96.2666° adds the
/// semi-diameter of the sun, because only this value matches wttr.in within 60 s.
const CIVIL_ZENITH: f64 = 96.2666;

/// Why the sun has no sunrise and no sunset on a day.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Polar {
    /// The sun stays above the horizon: the row shows `no sunset`.
    Day,
    /// The sun stays below the horizon: the row shows `no sunrise`.
    Night,
}

/// The sun events of one local day as UTC Unix seconds. An event that does not occur is `None`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SunTimes {
    pub(crate) dawn: Option<i64>,
    pub(crate) sunrise: Option<i64>,
    pub(crate) solar_noon: i64,
    pub(crate) sunset: Option<i64>,
    pub(crate) dusk: Option<i64>,
    /// `Some` when the day has no sunrise and no sunset.
    pub(crate) polar: Option<Polar>,
}

/// The equation of time in minutes and the declination in radians of the sun.
struct SunPosition {
    equation_of_time: f64,
    declination: f64,
}

/// Computes the equation of time and the declination at an instant (NOAA).
fn sun_position(unix_seconds: i64) -> SunPosition {
    let julian_day = unix_seconds as f64 / 86_400.0 + 2_440_587.5;
    let t = (julian_day - 2_451_545.0) / 36_525.0;
    let mean_longitude = (280.46646 + t * (36_000.769_83 + t * 0.000_303_2))
        .rem_euclid(360.0)
        .to_radians();
    let mean_anomaly = (357.52911 + t * (35_999.050_29 - 0.000_153_7 * t)).to_radians();
    let eccentricity = 0.016_708_634 - t * (0.000_042_037 + 0.000_000_126_7 * t);
    let center = mean_anomaly.sin() * (1.914_602 - t * (0.004_817 + 0.000_014 * t))
        + (2.0 * mean_anomaly).sin() * (0.019_993 - 0.000_101 * t)
        + (3.0 * mean_anomaly).sin() * 0.000_289;
    let omega = (125.04 - 1_934.136 * t).to_radians();
    let apparent_longitude =
        (mean_longitude.to_degrees() + center - 0.005_69 - 0.004_78 * omega.sin()).to_radians();
    let seconds = 21.448 - t * (46.815 + t * (0.000_59 - t * 0.001_813));
    let mean_obliquity = 23.0 + (26.0 + seconds / 60.0) / 60.0;
    let obliquity = (mean_obliquity + 0.002_56 * omega.cos()).to_radians();
    let declination = (obliquity.sin() * apparent_longitude.sin()).asin();
    let y = (obliquity / 2.0).tan().powi(2);
    let equation_of_time = 4.0
        * (y * (2.0 * mean_longitude).sin() - 2.0 * eccentricity * mean_anomaly.sin()
            + 4.0 * eccentricity * y * mean_anomaly.sin() * (2.0 * mean_longitude).cos()
            - 0.5 * y * y * (4.0 * mean_longitude).sin()
            - 1.25 * eccentricity * eccentricity * (2.0 * mean_anomaly).sin())
        .to_degrees();
    SunPosition {
        equation_of_time,
        declination,
    }
}

/// Gives the cosine of the hour angle at which the sun reaches a zenith angle. A value outside
/// [-1, 1] means that the sun never reaches it.
fn hour_angle_cosine(latitude: f64, declination: f64, zenith: f64) -> f64 {
    let latitude = latitude.to_radians();
    zenith.to_radians().cos() / (latitude.cos() * declination.cos())
        - latitude.tan() * declination.tan()
}

/// Gives the solar noon of the local day near a guess, refined twice.
fn solar_noon(midnight: i64, longitude: f64) -> i64 {
    let mut instant = midnight + cells::trunc_to_i64((720.0 - 4.0 * longitude) * 60.0);
    for _ in 0..2 {
        let position = sun_position(instant);
        instant = midnight
            + cells::trunc_to_i64(
                ((720.0 - 4.0 * longitude - position.equation_of_time) * 60.0).round(),
            );
    }
    instant
}

/// Gives the rise or set instant at a zenith angle, or `None` when the sun never reaches it.
fn event(
    noon: i64,
    midnight: i64,
    latitude: f64,
    longitude: f64,
    zenith: f64,
    rising: bool,
) -> Option<i64> {
    let sign = if rising { 1.0 } else { -1.0 };
    let mut instant = noon;
    for round in 0..3 {
        let position = sun_position(instant);
        let cosine = hour_angle_cosine(latitude, position.declination, zenith);
        if round == 0 && !(-1.0..=1.0).contains(&cosine) {
            return None;
        }
        let cosine = cosine.clamp(-1.0, 1.0);
        let hour_angle = cosine.acos().to_degrees();
        let minutes = 720.0 - 4.0 * (longitude + sign * hour_angle) - position.equation_of_time;
        instant = midnight + cells::trunc_to_i64((minutes * 60.0).round());
    }
    Some(instant)
}

/// Computes the sun events of a local civil date for a place.
///
/// The solar noon comes from the longitude. For a place whose UTC offset differs from
/// longitude / 15 by more than 12 hours, for example Apia, the times belong to the next day. The
/// sun times of two days differ by about one minute, so the caller does not shift the date.
pub(crate) fn sun_times(date: Date, latitude: f64, longitude: f64) -> SunTimes {
    let midnight = midnight_unix(date);
    let noon = solar_noon(midnight, longitude);
    let at = |zenith, rising| event(noon, midnight, latitude, longitude, zenith, rising);
    let sunrise = at(SUNRISE_ZENITH, true);
    let sunset = at(SUNRISE_ZENITH, false);
    let cosine = hour_angle_cosine(latitude, sun_position(noon).declination, SUNRISE_ZENITH);
    let polar = match cosine {
        ..-1.0 => Some(Polar::Day),
        1.0.. => Some(Polar::Night),
        _ => None,
    };
    SunTimes {
        dawn: at(CIVIL_ZENITH, true),
        sunrise,
        solar_noon: noon,
        sunset,
        dusk: at(CIVIL_ZENITH, false),
        polar,
    }
}

/// The sunrise, the sunset and the daylight of `date` at a point, in `zone`, each time after its
/// label: `<rise> 07:34  <set> 16:17  8:43 h daylight`. A polar day or night says so. The Forecast
/// box and the sheet share it.
pub(crate) fn sun_text(
    date: Date,
    (latitude, longitude): (f64, f64),
    zone: &TimeZone,
    [rise, set]: [&str; 2],
) -> String {
    let sun = sun_times(date, latitude, longitude);
    // The nearest minute, as the sun row of the Weather tab.
    let time = |seconds: i64| {
        Timestamp::from_second(seconds + 30).map_or_else(
            |_| "--:--".to_owned(),
            |instant| tuilibr::time::clock(&instant.to_zoned_datetime(zone.clone()), false),
        )
    };
    match (sun.sunrise, sun.sunset, sun.polar) {
        (Some(sunrise), Some(sunset), _) => {
            let minutes = (sunset - sunrise + 30) / 60;
            format!(
                "{rise} {}  {set} {}  {}:{:02} h daylight",
                time(sunrise),
                time(sunset),
                minutes / 60,
                minutes % 60
            )
        }
        (_, _, Some(Polar::Day)) => "no sunset: polar day".to_owned(),
        (_, _, Some(Polar::Night)) => "no sunrise: polar night".to_owned(),
        (sunrise, sunset, None) => [(rise, sunrise), (set, sunset)]
            .into_iter()
            .filter_map(|(label, seconds)| Some(format!("{label} {}", time(seconds?))))
            .collect::<Vec<_>>()
            .join("  "),
    }
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    const NOVEMBER_19: Date = date(2026, 11, 19);

    /// Gives the UTC Unix seconds of a UTC clock time on a date.
    fn utc(date: Date, hours: i64, minutes: i64, seconds: i64) -> i64 {
        midnight_unix(date) + hours * 3600 + minutes * 60 + seconds
    }

    fn assert_near(actual: Option<i64>, expected: i64, tolerance: i64, label: &str) {
        let actual = actual.unwrap_or_else(|| panic!("{label}: no time"));
        assert!(
            (actual - expected).abs() <= tolerance,
            "{label}: off by {} s",
            actual - expected
        );
    }

    #[test]
    fn leipzig_matches_wttr_in() {
        let times = sun_times(NOVEMBER_19, 51.3392, 12.3811);
        // Europe/Berlin is UTC+1 on this date.
        assert_near(times.dawn, utc(NOVEMBER_19, 5, 54, 50), 60, "dawn");
        assert_near(times.sunrise, utc(NOVEMBER_19, 6, 34, 23), 60, "sunrise");
        assert_near(
            Some(times.solar_noon),
            utc(NOVEMBER_19, 10, 55, 50),
            60,
            "noon",
        );
        assert_near(times.sunset, utc(NOVEMBER_19, 15, 17, 33), 60, "sunset");
        assert_near(times.dusk, utc(NOVEMBER_19, 15, 56, 38), 60, "dusk");
        assert_eq!(times.polar, None);
    }

    #[test]
    fn other_places_match_open_meteo() {
        // (latitude, longitude, UTC offset in hours, sunrise, sunset) in local clock minutes.
        let cases = [
            ("Lisbon", 38.746_044, -9.175_565, 0, (7, 23), (17, 20)),
            ("New York", 40.710_335, -73.99308, -5, (6, 47), (16, 34)),
            ("Sydney", -33.848_858, 151.19551, 11, (5, 41), (19, 39)),
        ];
        for (name, latitude, longitude, offset, rise, set) in cases {
            let times = sun_times(NOVEMBER_19, latitude, longitude);
            assert_near(
                times.sunrise,
                utc(NOVEMBER_19, rise.0 - offset, rise.1, 0),
                120,
                name,
            );
            assert_near(
                times.sunset,
                utc(NOVEMBER_19, set.0 - offset, set.1, 0),
                120,
                name,
            );
        }
    }

    #[test]
    fn tromso_has_polar_night_in_december() {
        let times = sun_times(date(2026, 12, 15), 69.65, 18.96);
        assert_eq!((times.sunrise, times.sunset), (None, None));
        assert_eq!(times.polar, Some(Polar::Night));
        assert!(
            times.dawn.is_some() && times.dusk.is_some(),
            "civil twilight still occurs"
        );
    }

    #[test]
    fn tromso_has_polar_day_in_june() {
        let times = sun_times(date(2026, 6, 21), 69.65, 18.96);
        assert_eq!((times.sunrise, times.sunset), (None, None));
        assert_eq!(times.polar, Some(Polar::Day));
        assert_eq!((times.dawn, times.dusk), (None, None));
    }

    #[test]
    fn edge_days_of_the_polar_day_keep_both_events() {
        let cases = [
            (66.0, date(2026, 6, 12)),
            (68.0, date(2026, 7, 17)),
            (72.0, date(2026, 5, 8)),
            (72.0, date(2026, 8, 4)),
            (-69.65, date(2026, 11, 19)),
        ];
        for (latitude, date) in cases {
            let times = sun_times(date, latitude, 18.96);
            let both = times.sunrise.is_some() && times.sunset.is_some();
            assert!(both || times.polar.is_some(), "{latitude} {date:?}");
        }
    }

    #[test]
    fn events_keep_their_order() {
        let times = sun_times(NOVEMBER_19, 51.3392, 12.3811);
        let order = [
            times.dawn,
            times.sunrise,
            Some(times.solar_noon),
            times.sunset,
            times.dusk,
        ];
        assert!(order.windows(2).all(|pair| pair[0] < pair[1]));
    }

    #[test]
    fn the_sun_text_gives_the_times_the_daylight_and_the_polar_days() {
        let labels = ["up", "down"];
        let summer = date(2026, 6, 21);
        let text = sun_text(summer, (50.9, 10.3), &TimeZone::UTC, labels);
        // 05:05 and 21:37 in summer time.
        assert_eq!(text, "up 03:05  down 19:37  16:32 h daylight");
        let berlin = TimeZone::get("Europe/Berlin").unwrap();
        let text = sun_text(summer, (50.9, 10.3), &berlin, labels);
        assert_eq!(text, "up 05:05  down 21:37  16:32 h daylight");
        let svalbard = (78.2, 15.6);
        assert_eq!(
            sun_text(summer, svalbard, &TimeZone::UTC, labels),
            "no sunset: polar day"
        );
        assert_eq!(
            sun_text(date(2026, 12, 21), svalbard, &TimeZone::UTC, labels),
            "no sunrise: polar night"
        );
    }
}
