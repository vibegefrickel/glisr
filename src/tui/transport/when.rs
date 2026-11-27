//! The time of the search: `d 7:00` departs at 7:00, `a 10:00` arrives by 10:00. A time without a
//! letter departs. A date before the time, as in `d 18.5.2026 7:00`, picks the day, else the
//! search runs today. Pure.

use jiff::{Timestamp, civil::Date, civil::Time, tz::TimeZone};

/// The typed time: by the departure or by the arrival, on a day or today.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct When {
    pub(crate) arrive_by: bool,
    /// `None`: the day of the search.
    pub(crate) date: Option<Date>,
    pub(crate) time: Time,
}

impl When {
    /// The moment of this time on its date, else on `today`, in `zone`. A time in the hour that
    /// the change to the summer time skips moves one hour forward.
    pub(crate) fn on(self, today: Date, zone: &TimeZone) -> Result<Timestamp, String> {
        let date = self.date.unwrap_or(today);
        zone.to_ambiguous_timestamp(date.to_datetime(self.time))
            .compatible()
            .map_err(|error| format!("the time {date} {}: {error}", self.time))
    }

    /// The text of the field for this time, the reverse of `parse`.
    pub(crate) fn text(self) -> String {
        let letter = if self.arrive_by { 'a' } else { 'd' };
        let time = self.time.strftime("%-H:%M");
        match self.date {
            Some(date) => format!("{letter} {} {time}", date.strftime("%-d.%-m.%Y")),
            None => format!("{letter} {time}"),
        }
    }
}

/// Reads `d 7:00`, `a 10:30`, `7:00`, `d 7`, `a10` or `d 18.5.2026 7:00`. The hour runs from 0
/// to 23.
pub(crate) fn parse(text: &str) -> Result<When, String> {
    let text = text.trim();
    let (arrive_by, rest) = if let Some(rest) = text.strip_prefix(['a', 'A']) {
        (true, rest)
    } else if let Some(rest) = text.strip_prefix(['d', 'D']) {
        (false, rest)
    } else {
        (false, text)
    };
    let error = || format!("\"{text}\" is no time: type d 7:00, a 10:00 or d 18.5.2026 7:00");
    let rest = rest.trim();
    let (date, rest) = match rest.split_once(char::is_whitespace) {
        Some((first, time)) if first.contains('.') => (Some(day(first).ok_or_else(error)?), time),
        _ => (None, rest),
    };
    let rest = rest.trim();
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
    Ok(When {
        arrive_by,
        date,
        time,
    })
}

/// Reads `18.5.2026`. A missing part or a day that the month does not have gives `None`.
fn day(text: &str) -> Option<Date> {
    let mut parts = text.split('.').map(str::parse::<i16>);
    let (Some(Ok(day)), Some(Ok(month)), Some(Ok(year)), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return None;
    };
    Date::new(year, i8::try_from(month).ok()?, i8::try_from(day).ok()?).ok()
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
                date: None,
                time: time(7, 0, 0, 0)
            })
        );
        assert_eq!(
            parse(" a 10:30 "),
            Ok(When {
                arrive_by: true,
                date: None,
                time: time(10, 30, 0, 0)
            })
        );
        assert_eq!(parse("A10").unwrap().time, time(10, 0, 0, 0));
        assert!(!parse("D 7").unwrap().arrive_by);
        assert!(!parse("16:45").unwrap().arrive_by);
    }

    #[test]
    fn a_date_before_the_time_picks_the_day() {
        assert_eq!(
            parse("a 18.5.2026 10:00"),
            Ok(When {
                arrive_by: true,
                date: Some(date(2026, 5, 18)),
                time: time(10, 0, 0, 0)
            })
        );
        let when = parse("1.12.2026  7").unwrap();
        assert_eq!(when.date, Some(date(2026, 12, 1)));
        assert_eq!(when.text(), "d 1.12.2026 7:00");
    }

    #[test]
    fn a_bad_time_is_an_error_that_shows_the_format() {
        for text in [
            "",
            "d",
            "x 7:00",
            "d 24:00",
            "a 7:60",
            "d 7:5:0",
            "d 123",
            "d -1",
            "d 7:",
            "d 31.2.2026 7:00",
            "d 18.5 7:00",
            "d 18.5.2026.1 7:00",
            "d 18.x.2026 7:00",
            "d 18.300.2026 7:00",
            "d 18.5.2026",
        ] {
            let error = parse(text).unwrap_err();
            assert!(error.contains("type d 7:00, a 10:00"), "{text}: {error}");
        }
    }

    #[test]
    fn the_time_lands_on_its_date_or_today_in_the_zone_and_writes_its_text() {
        let berlin = TimeZone::get("Europe/Berlin").unwrap();
        let today = date(2026, 5, 18);
        let when = parse("d 7:05").unwrap();
        let moment = when.on(today, &berlin).unwrap();
        assert_eq!(moment, "2026-05-18T05:05:00Z".parse().unwrap());
        assert_eq!(when.text(), "d 7:05");
        let skipped = parse("a 29.3.2026 2:30").unwrap();
        let moment = skipped.on(today, &berlin).unwrap();
        assert_eq!(moment, "2026-03-29T01:30:00Z".parse().unwrap());
        assert_eq!(skipped.text(), "a 29.3.2026 2:30");
    }

    #[test]
    fn a_time_beyond_the_last_instant_is_an_error_with_the_date() {
        let when = When {
            arrive_by: false,
            date: None,
            time: time(23, 0, 0, 0),
        };
        let error = when.on(date(9999, 12, 31), &TimeZone::UTC).unwrap_err();
        assert!(error.starts_with("the time 9999-12-31 23:00:00"), "{error}");
    }
}
