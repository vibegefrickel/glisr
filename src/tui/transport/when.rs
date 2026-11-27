//! The time of `f`: `d 7:00` departs at 7:00, `a 10:00` arrives by 10:00. A time without a
//! letter departs. Pure.

use jiff::{Timestamp, civil::Date, civil::Time, tz::TimeZone};

/// The typed time: by the departure or by the arrival.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct When {
    pub(crate) arrive_by: bool,
    pub(crate) time: Time,
}

impl When {
    /// The moment of this time on `date` in `zone`. A time in the hour that the change to the
    /// summer time skips moves one hour forward.
    pub(crate) fn on(self, date: Date, zone: &TimeZone) -> Result<Timestamp, String> {
        zone.to_ambiguous_timestamp(date.to_datetime(self.time))
            .compatible()
            .map_err(|error| format!("the time {date} {}: {error}", self.time))
    }

    /// The text of the prompt for this time, so a second `f` starts from the last search.
    pub(crate) fn text(self) -> String {
        let letter = if self.arrive_by { 'a' } else { 'd' };
        format!("{letter} {}", self.time.strftime("%-H:%M"))
    }
}

/// Reads `d 7:00`, `a 10:30`, `7:00`, `d 7` or `a10`. The hour runs from 0 to 23.
pub(crate) fn parse(text: &str) -> Result<When, String> {
    let text = text.trim();
    let (arrive_by, rest) = if let Some(rest) = text.strip_prefix(['a', 'A']) {
        (true, rest)
    } else if let Some(rest) = text.strip_prefix(['d', 'D']) {
        (false, rest)
    } else {
        (false, text)
    };
    let rest = rest.trim();
    let error = || format!("\"{text}\" is no time: type d 7:00 or a 10:00");
    let (hour, minute) = rest.split_once(':').unwrap_or((rest, "0"));
    let all_digits = |part: &str| {
        !part.is_empty() && part.len() <= 2 && part.bytes().all(|byte| byte.is_ascii_digit())
    };
    if !all_digits(hour) || !all_digits(minute) {
        return Err(error());
    }
    let explain = |cause: &dyn std::fmt::Display| format!("{}: {cause}", error());
    let hour: i8 = hour.parse().map_err(|cause| explain(&cause))?;
    let minute: i8 = minute.parse().map_err(|cause| explain(&cause))?;
    let time = Time::new(hour, minute, 0, 0).map_err(|cause| explain(&cause))?;
    Ok(When { arrive_by, time })
}

#[cfg(test)]
mod tests {
    use jiff::civil::{date, time};

    use super::*;

    #[test]
    fn a_letter_picks_the_departure_or_the_arrival() {
        assert_eq!(
            parse("d 7:00"),
            Ok(When {
                arrive_by: false,
                time: time(7, 0, 0, 0)
            })
        );
        assert_eq!(
            parse(" a 10:30 "),
            Ok(When {
                arrive_by: true,
                time: time(10, 30, 0, 0)
            })
        );
        assert_eq!(parse("A10").unwrap().time, time(10, 0, 0, 0));
        assert!(!parse("D 7").unwrap().arrive_by);
        assert!(!parse("16:45").unwrap().arrive_by);
    }

    #[test]
    fn a_bad_time_is_an_error_that_shows_the_format() {
        for text in [
            "", "d", "x 7:00", "d 24:00", "a 7:60", "d 7:5:0", "d 123", "d -1", "d 7:",
        ] {
            let error = parse(text).unwrap_err();
            assert!(error.contains("type d 7:00 or a 10:00"), "{text}: {error}");
        }
    }

    #[test]
    fn the_time_lands_on_the_date_in_the_zone_and_writes_its_prompt() {
        let berlin = TimeZone::get("Europe/Berlin").unwrap();
        let when = parse("d 7:05").unwrap();
        let moment = when.on(date(2026, 5, 18), &berlin).unwrap();
        assert_eq!(moment, "2026-05-18T05:05:00Z".parse().unwrap());
        assert_eq!(when.text(), "d 7:05");
        let skipped = parse("a 2:30").unwrap();
        let moment = skipped.on(date(2026, 3, 29), &berlin).unwrap();
        assert_eq!(moment, "2026-03-29T01:30:00Z".parse().unwrap());
        assert_eq!(skipped.text(), "a 2:30");
    }

    #[test]
    fn a_time_beyond_the_last_instant_is_an_error_with_the_date() {
        let when = When {
            arrive_by: false,
            time: time(23, 0, 0, 0),
        };
        let error = when.on(date(9999, 12, 31), &TimeZone::UTC).unwrap_err();
        assert!(error.starts_with("the time 9999-12-31 23:00:00"), "{error}");
    }
}
