//! The dates of an adventure in the prompt of `d`, in spoken words (`tuilibr::time::Spoken`):
//! `18.5.2026`, `tomorrow`, `in 2 days` or `next sat` for one day, and two days with `to`,
//! `bis`, `until` or a dash between them for several days: `sat to mon`, `18.5.-20.5.`. The empty
//! text removes the dates. The spoken times of the Transport tab share `in_days`.

use std::borrow::Cow;

use jiff::{ToSpan, civil::Date};
use tuilibr::time::Spoken;

/// The example of the errors.
const EXAMPLE: &str =
    "write a day as 18.5.2026, tomorrow, in 2 days or next sat, or the days as sat to mon";

/// The most days of `in 30 days`. A larger number is no date.
const MOST_DAYS: i64 = 30;

/// The words and the dashes between the first and the last day.
const LINKS: [&str; 5] = [" to ", " bis ", " until ", "–", "-"];

/// The first and the last day of the typed text on `today`. One day has the same first and last
/// day. The last day reads from the first day on, so `sat to mon` ends on the monday after. The
/// empty text gives `None`. A range whose end comes before its start is an error, because the
/// two dates can hold a typo.
pub(crate) fn parse(text: &str, today: Date) -> Result<Option<(Date, Date)>, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    let (start, end) = match day(text, today) {
        Ok(day) => (day, day),
        Err(error) => range(text, today).ok_or(error)?,
    };
    if end < start {
        return Err(format!(
            "the last day {} comes before the first day {}",
            day_text(end),
            day_text(start)
        ));
    }
    Ok(Some((start, end)))
}

/// The first split of `text` at a link whose two halves are each one day. A dash also stands
/// inside `2026-05-18`, so each place of each link counts.
fn range(text: &str, today: Date) -> Option<(Date, Date)> {
    let lower = text.to_lowercase();
    LINKS.iter().find_map(|link| {
        lower.match_indices(link).find_map(|(at, _)| {
            let first = day(text.get(..at)?, today).ok()?;
            let last = day(text.get(at + link.len()..)?, first).ok()?;
            Some((first, last))
        })
    })
}

/// `text` with the first `in 2 days` as the date that `Spoken` reads, as `7.12.2026`, because
/// `Spoken` has no words for a count of days. The count goes from 1 to `MOST_DAYS`. Without
/// these words, the text stays as it is.
pub(crate) fn in_days(text: &str, today: Date) -> Cow<'_, str> {
    let mut words: Vec<&str> = text.split_whitespace().collect();
    let found = words.windows(3).enumerate().find_map(|(at, window)| {
        let [lead, count, unit] = window else {
            return None;
        };
        let days = count
            .parse::<i64>()
            .ok()
            .filter(|days| (1..=MOST_DAYS).contains(days))?;
        let is_days = ["day", "days"]
            .iter()
            .any(|word| unit.eq_ignore_ascii_case(word));
        (lead.eq_ignore_ascii_case("in") && is_days)
            .then(|| today.checked_add(days.days()).ok())
            .flatten()
            .map(|date| (at, date))
    });
    let Some((at, date)) = found else {
        return Cow::Borrowed(text);
    };
    let date = day_text(date);
    words.splice(at..at + 3, [date.as_str()]);
    Cow::Owned(words.join(" "))
}

/// One day in spoken words: a date and no time and no other word.
fn day(text: &str, today: Date) -> Result<Date, String> {
    let text = text.trim();
    let spoken = Spoken::parse(&in_days(text, today), today)?;
    match spoken.date {
        Some(date) if spoken.time.is_none() && spoken.rest.is_empty() => Ok(date),
        _ => Err(format!("\"{text}\" is no date: {EXAMPLE}")),
    }
}

/// The text of the dates for the prompt, the reverse of `parse`. An end date before the start
/// date or the same day shows one day.
pub(crate) fn text(start: Option<Date>, end: Option<Date>) -> String {
    let Some(start) = start else {
        return String::new();
    };
    match end.filter(|&end| end > start) {
        Some(end) => format!("{}-{}", day_text(start), day_text(end)),
        None => day_text(start),
    }
}

/// `18.5.2026`, without leading zeros.
fn day_text(date: Date) -> String {
    format!("{}.{}.{}", date.day(), date.month(), date.year())
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    /// Sunday 29 November 2026.
    fn today() -> Date {
        date(2026, 11, 29)
    }

    fn read(text: &str) -> Result<Option<(Date, Date)>, String> {
        parse(text, today())
    }

    #[test]
    fn one_day_has_the_same_first_and_last_day() {
        let may = date(2026, 5, 18);
        assert_eq!(read("18.5.2026"), Ok(Some((may, may))));
        assert_eq!(read("  18.05.2026 "), Ok(Some((may, may))));
        let monday = date(2026, 11, 30);
        assert_eq!(read("tomorrow"), Ok(Some((monday, monday))));
        assert_eq!(read("morgen"), Ok(Some((monday, monday))));
        let saturday = date(2026, 12, 5);
        assert_eq!(read("next sat"), Ok(Some((saturday, saturday))));
        let tuesday = date(2026, 12, 1);
        assert_eq!(read("in 2 days"), Ok(Some((tuesday, tuesday))));
        assert_eq!(read("In 1 Day"), Ok(Some((monday, monday))));
        assert_eq!(
            read("in 2 days to in 3 days"),
            Ok(Some((tuesday, date(2026, 12, 4))))
        );
    }

    #[test]
    fn in_days_writes_a_date_for_one_to_thirty_days() {
        let today = today();
        assert_eq!(
            in_days("Bern, in 2 days 16:00", today),
            "Bern, 1.12.2026 16:00"
        );
        assert_eq!(in_days("in 30 days", today), "29.12.2026");
        for text in [
            "in 0 days",
            "in 31 days",
            "in two days",
            "Bern in 2 weeks",
            "in 2",
        ] {
            assert_eq!(in_days(text, today), text);
        }
    }

    #[test]
    fn a_range_gives_the_first_and_the_last_day() {
        let range = Some((date(2026, 5, 18), date(2026, 5, 20)));
        assert_eq!(read("18.5.2026-20.5.2026"), Ok(range));
        assert_eq!(read("18.5.2026 - 20.5.2026"), Ok(range));
        assert_eq!(read("18.5.2026–20.5.2026"), Ok(range));
        assert_eq!(read("2026-05-18-2026-05-20"), Ok(range));
        let new_year = Some((date(2026, 12, 30), date(2027, 1, 2)));
        assert_eq!(read("30.12.2026-2.1.2027"), Ok(new_year));
        assert_eq!(read("30.12. to 2.1."), Ok(new_year));
        let weekend = Some((date(2026, 12, 5), date(2026, 12, 7)));
        assert_eq!(read("sat to mon"), Ok(weekend));
        assert_eq!(read("Samstag bis Montag"), Ok(weekend));
        assert_eq!(read("next sat until mon"), Ok(weekend));
    }

    #[test]
    fn a_reversed_range_is_an_error() {
        let error = read("20.5.2026-18.5.2026").unwrap_err();
        assert_eq!(
            error,
            "the last day 18.5.2026 comes before the first day 20.5.2026"
        );
    }

    #[test]
    fn a_bad_text_is_an_error() {
        for text in [
            "Bern",
            "tomorrow at 9",
            "a.b.cdef",
            "18.5.2026-",
            "18.5.2026-20.5.2026-22.5.2026",
            "31.2.2026",
            "in 31 days",
        ] {
            let error = read(text).unwrap_err();
            assert!(
                error.contains(text.trim_end_matches('-')),
                "{text}: {error}"
            );
        }
    }

    #[test]
    fn the_empty_text_removes_the_dates() {
        assert_eq!(read(""), Ok(None));
        assert_eq!(read("   "), Ok(None));
    }

    #[test]
    fn the_text_is_the_reverse_of_the_parse() {
        let (start, end) = (date(2026, 5, 18), date(2026, 5, 20));
        assert_eq!(text(None, None), "");
        assert_eq!(text(None, Some(end)), "");
        assert_eq!(text(Some(start), None), "18.5.2026");
        assert_eq!(text(Some(start), Some(start)), "18.5.2026");
        assert_eq!(text(Some(end), Some(start)), "20.5.2026");
        assert_eq!(text(Some(start), Some(end)), "18.5.2026-20.5.2026");
        assert_eq!(read(&text(Some(start), Some(end))), Ok(Some((start, end))));
    }
}
