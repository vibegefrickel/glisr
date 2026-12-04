//! The moment of the search from the spoken time of the line (`tuilibr::time::Spoken`): `around
//! 11` departs from 10:30, `at 11` departs at 11:00, and `by 18` arrives by 18:00. A line
//! without a time departs now, a date without a time departs at `LEAVE_AT`, and a time without a
//! date is today, or tomorrow when it is more than 30 minutes before the clock. Pure.

use jiff::{
    SignedDuration, Timestamp,
    civil::{Date, Time},
    tz::TimeZone,
};
use tuilibr::time::{Anchor, Spoken};

/// The departure on a day without a time, and of the way there of `gt`.
pub(crate) const LEAVE_AT: Time = Time::constant(7, 0, 0, 0);
/// The margin of `around`, and how far a time without a date can be before the clock.
const MARGIN: SignedDuration = SignedDuration::from_mins(30);

/// The moment of the search and whether the trip arrives by it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Moment {
    pub(crate) time: Timestamp,
    pub(crate) arrive_by: bool,
}

/// Reads `line` at the clock `now` in `zone`: the destination with the time words, and the
/// moment of the search.
pub(crate) fn read(
    line: &str,
    now: Timestamp,
    zone: &TimeZone,
) -> Result<(Spoken, Moment), String> {
    let spoken = parse(line, today(now, zone))?;
    let moment = moment(&spoken, now, zone)?;
    Ok((spoken, moment))
}

/// The words that can stand before the destination, as in `tomorrow at 9 to Bern`.
const LEADS: [&str; 2] = ["to", "nach"];

/// Parses `line` on `today`. A lead word before the destination is no part of its name.
pub(crate) fn parse(line: &str, today: Date) -> Result<Spoken, String> {
    let mut spoken = Spoken::parse(line, today)?;
    if let Some((lead, name)) = spoken.rest.split_once(' ')
        && LEADS.iter().any(|word| lead.eq_ignore_ascii_case(word))
    {
        spoken.rest = name.to_owned();
    }
    Ok(spoken)
}

/// The moment of `spoken`, by the rules of the module.
fn moment(spoken: &Spoken, now: Timestamp, zone: &TimeZone) -> Result<Moment, String> {
    let Some(time) = spoken.time.or_else(|| spoken.date.and(Some(LEAVE_AT))) else {
        return Ok(Moment {
            time: now,
            arrive_by: false,
        });
    };
    let stated = at(day(spoken, now, zone)?, time, zone)?;
    Ok(match spoken.anchor {
        Anchor::Around => Moment {
            time: stated - MARGIN,
            arrive_by: false,
        },
        Anchor::At => Moment {
            time: stated,
            arrive_by: false,
        },
        Anchor::By => Moment {
            time: stated,
            arrive_by: true,
        },
    })
}

/// The day of `spoken`: its date, else today, or tomorrow for a time that is more than 30
/// minutes before `now`.
pub(crate) fn day(spoken: &Spoken, now: Timestamp, zone: &TimeZone) -> Result<Date, String> {
    let today = today(now, zone);
    let (None, Some(time)) = (spoken.date, spoken.time) else {
        return Ok(spoken.date.unwrap_or(today));
    };
    if at(today, time, zone)? >= now - MARGIN {
        return Ok(today);
    }
    today
        .tomorrow()
        .map_err(|error| format!("the day after {today}: {error}"))
}

/// The text of the dim row under the line: the day unless it is today, then the departure or
/// the arrival, as `Mon 30 Nov, departs from 10:30`.
pub(crate) fn describe(spoken: &Spoken, moment: Moment, now: Timestamp, zone: &TimeZone) -> String {
    if spoken.time.is_none() && spoken.date.is_none() {
        return "departs now".to_owned();
    }
    let zoned = moment.time.to_zoned_datetime(zone.clone());
    let verb = if moment.arrive_by {
        "arrives by"
    } else {
        "departs from"
    };
    let clock = zoned.strftime("%-H:%M");
    let today = today(now, zone);
    if zoned.date() == today {
        return format!("{verb} {clock}");
    }
    let day = if zoned.year() == today.year() {
        "%a %-d %b"
    } else {
        "%a %-d %b %Y"
    };
    format!("{}, {verb} {clock}", zoned.strftime(day))
}

/// The day and the hour of the way back of a transport without an adventure: the first full
/// hour after the arrival of the way there, in `zone`.
pub(crate) fn hour_after(arrival: Timestamp, zone: &TimeZone) -> (Date, Time) {
    let local = arrival.to_zoned_datetime(zone.clone()).datetime();
    let hour = local
        .with()
        .minute(0)
        .second(0)
        .subsec_nanosecond(0)
        .build()
        .unwrap_or(local)
        .saturating_add(SignedDuration::from_hours(1));
    (hour.date(), hour.time())
}

/// The day of `now` in `zone`.
fn today(now: Timestamp, zone: &TimeZone) -> Date {
    now.to_zoned_datetime(zone.clone()).date()
}

/// The moment of `time` on `date` in `zone`. A time in the hour that the change to the summer
/// time skips moves one hour forward.
fn at(date: Date, time: Time, zone: &TimeZone) -> Result<Timestamp, String> {
    zone.to_ambiguous_timestamp(date.to_datetime(time))
        .compatible()
        .map_err(|error| format!("the time {date} {time}: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Noon on Sunday 29 November 2026 in UTC.
    fn noon() -> Timestamp {
        "2026-11-29T12:00:00Z".parse().unwrap()
    }

    #[test]
    fn a_lead_word_before_the_destination_is_no_part_of_its_name() {
        let utc = &TimeZone::UTC;
        let (spoken, moment) =
            read("next tue around 13 oclock to Hopfgarten", noon(), utc).unwrap();
        assert_eq!(spoken.rest, "Hopfgarten");
        assert_eq!(moment.time.to_string(), "2026-12-01T12:30:00Z");
        assert_eq!(
            read("Nach Bern Hbf", noon(), utc).unwrap().0.rest,
            "Bern Hbf"
        );
        assert_eq!(read("to", noon(), utc).unwrap().0.rest, "to");
        assert_eq!(read("Tokyo", noon(), utc).unwrap().0.rest, "Tokyo");
    }

    #[test]
    fn the_way_back_departs_at_the_first_full_hour_after_the_arrival() {
        let hour = |arrival: &str| {
            let (date, time) = hour_after(arrival.parse().unwrap(), &TimeZone::UTC);
            format!("{date} {time}")
        };
        assert_eq!(hour("2026-05-18T08:42:00Z"), "2026-05-18 09:00:00");
        assert_eq!(hour("2026-05-18T09:00:00Z"), "2026-05-18 10:00:00");
        assert_eq!(hour("2026-05-18T23:30:00Z"), "2026-05-19 00:00:00");
    }

    /// The moment of `line` at noon in UTC, as text.
    fn moment_of(line: &str) -> (String, bool) {
        let (_, moment) = read(line, noon(), &TimeZone::UTC).unwrap();
        (moment.time.to_string(), moment.arrive_by)
    }

    /// The dim row of `line` at noon in UTC.
    fn described(line: &str) -> String {
        let (spoken, moment) = read(line, noon(), &TimeZone::UTC).unwrap();
        describe(&spoken, moment, noon(), &TimeZone::UTC)
    }

    #[test]
    fn around_departs_30_minutes_before_at_departs_and_by_arrives() {
        let around = ("2026-11-30T10:30:00Z".to_owned(), false);
        assert_eq!(moment_of("Bern tomorrow around 11"), around);
        let at = ("2026-11-30T11:00:00Z".to_owned(), false);
        assert_eq!(moment_of("Bern tomorrow at 11"), at);
        let by = ("2026-11-30T11:00:00Z".to_owned(), true);
        assert_eq!(moment_of("Bern tomorrow by 11"), by);
    }

    #[test]
    fn no_time_departs_now_and_a_date_without_a_time_departs_at_seven() {
        assert_eq!(
            moment_of("Bern"),
            ("2026-11-29T12:00:00Z".to_owned(), false)
        );
        let seven = ("2026-11-30T07:00:00Z".to_owned(), false);
        assert_eq!(moment_of("Bern tomorrow"), seven);
    }

    #[test]
    fn a_time_without_a_date_is_today_or_tomorrow_when_it_is_long_past() {
        assert_eq!(moment_of("Bern at 18").0, "2026-11-29T18:00:00Z");
        // A bare hour after a place is a word of the place, as the parser reads `Raum 3`.
        assert_eq!(moment_of("Bern 18").0, "2026-11-29T12:00:00Z");
        assert_eq!(moment_of("Bern at 11:30").0, "2026-11-29T11:30:00Z");
        assert_eq!(moment_of("Bern at 11:29").0, "2026-11-30T11:29:00Z");
    }

    #[test]
    fn the_skipped_hour_of_the_summer_time_moves_forward() {
        let zone = TimeZone::get("Europe/Berlin").unwrap();
        let (_, moment) = read("Bern 29.3.2027 at 2:30", noon(), &zone).unwrap();
        assert_eq!(moment.time.to_string(), "2027-03-29T00:30:00Z");
        let (_, moment) = read("Bern 28.3.2027 at 2:30", noon(), &zone).unwrap();
        assert_eq!(moment.time.to_string(), "2027-03-28T01:30:00Z");
    }

    #[test]
    fn the_dim_row_names_the_day_unless_today_and_the_departure_or_the_arrival() {
        assert_eq!(described("Bern"), "departs now");
        assert_eq!(described("Bern by 18"), "arrives by 18:00");
        assert_eq!(
            described("Bern tomorrow around 11"),
            "Mon 30 Nov, departs from 10:30"
        );
        assert_eq!(described("Bern 4.1."), "Mon 4 Jan 2027, departs from 7:00");
    }

    #[test]
    fn a_bad_date_is_the_error_of_the_parser() {
        let error = read("Bern 31.2.", noon(), &TimeZone::UTC).unwrap_err();
        assert!(error.contains("31.2."), "{error}");
    }
}
