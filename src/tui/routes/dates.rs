//! The dates of an adventure in the prompt of `d`, in spoken words (`tuilibr::time::Spoken`):
//! `18.5.2026`, `tomorrow`, `in 2 days` or `next sat` for one day, and two days with `to`,
//! `bis`, `until` or a dash between them for several days: `sat to mon`, `18.5.-20.5.`. The empty
//! text removes the dates. `tuilibr::time::Spoken` reads `in 2 days` itself. Commas separate the
//! ranges of a trip in parts: `2.5.-3.5.2026, 16.5.-17.5.2026`.

use jiff::{ToSpan, civil::Date};
use tuilibr::time::Spoken;

use crate::model::{DateRange, joined};

/// The example of the errors.
const EXAMPLE: &str = "write a day as 18.5.2026, 20260518, tomorrow, in 2 days or next sat, or the \
                       days as sat to mon";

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

/// The ranges of the typed text on `today`, separated by commas, each in a form of `parse`. The
/// ranges come sorted, and two ranges that touch join, as in the import. Two ranges that share a
/// day are an error. The empty text gives none.
pub(crate) fn parse_ranges(text: &str, today: Date) -> Result<Vec<DateRange>, String> {
    let mut ranges = Vec::new();
    for piece in text.split(',') {
        ranges.extend(parse(piece, today)?);
    }
    ranges.sort();
    if let Some(pair) = ranges.windows(2).find(|pair| pair[1].0 <= pair[0].1) {
        return Err(format!(
            "the ranges {} and {} overlap",
            text_of(pair[0]),
            text_of(pair[1])
        ));
    }
    Ok(joined(ranges))
}

/// The text of the ranges for the prompt, the reverse of `parse_ranges`.
pub(crate) fn ranges_text(ranges: &[DateRange]) -> String {
    ranges
        .iter()
        .map(|&range| text_of(range))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The text of one range.
fn text_of((start, end): DateRange) -> String {
    text(Some(start), Some(end))
}

/// The first split of `text` at a link whose two halves are each one day. A dash also stands
/// inside `2026-05-18`, so each place of each link counts.
fn range(text: &str, today: Date) -> Option<(Date, Date)> {
    let lower = text.to_lowercase();
    LINKS.iter().find_map(|link| {
        lower.match_indices(link).find_map(|(at, _)| {
            let start = text.get(..at)?;
            let first = day(start, today).ok()?;
            let last = day(text.get(at + link.len()..)?, first).ok()?;
            Some((before(start, first, last), last))
        })
    })
}

/// A first day without a year after the last day reads again as the latest such day on or before
/// the last day, so `2.5.-3.5.2026` of a past trip stays in 2026. The same month and day tell a
/// date without a year from a word such as `tomorrow`.
fn before(text: &str, first: Date, last: Date) -> Date {
    if first <= last {
        return first;
    }
    let Some(reference) = last
        .checked_sub(1.year())
        .ok()
        .and_then(|day| day.tomorrow().ok())
    else {
        return first;
    };
    day(text, reference)
        .ok()
        .filter(|again| (again.month(), again.day()) == (first.month(), first.day()))
        .unwrap_or(first)
}

/// One day in spoken words: a date and no time and no other word. Eight digits are a compact
/// date, `20260901`.
fn day(text: &str, today: Date) -> Result<Date, String> {
    let text = text.trim();
    if text.len() == 8 && text.bytes().all(|byte| byte.is_ascii_digit()) {
        return Date::strptime("%Y%m%d", text)
            .map_err(|error| format!("\"{text}\" is no date: {error}"));
    }
    let spoken = Spoken::parse(text, today)?;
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
    fn eight_digits_are_a_compact_date() {
        let range = Some((date(2026, 9, 1), date(2026, 9, 3)));
        assert_eq!(read("20260901-20260903"), Ok(range));
        assert_eq!(read("20260901 to 20260903"), Ok(range));
        assert_eq!(
            read("20260901"),
            Ok(Some((date(2026, 9, 1), date(2026, 9, 1))))
        );
        read("20261301").unwrap_err();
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

    #[test]
    fn commas_separate_the_ranges_and_the_ranges_come_sorted() {
        let first = (date(2026, 5, 2), date(2026, 5, 3));
        let second = (date(2026, 5, 16), date(2026, 5, 17));
        let parts = parse_ranges("20260516-20260517, 20260502-20260503", today());
        assert_eq!(parts, Ok(vec![first, second]));
        let parts = parse_ranges("2.5.2026-3.5.2026,16.5.2026 to 17.5.2026,", today());
        assert_eq!(parts, Ok(vec![first, second]));
        assert_eq!(
            parse_ranges("18.5.2026", today()),
            Ok(vec![(date(2026, 5, 18), date(2026, 5, 18))])
        );
        assert_eq!(parse_ranges(" ", today()), Ok(Vec::new()));
        assert_eq!(
            ranges_text(&[first, second]),
            "2.5.2026-3.5.2026, 16.5.2026-17.5.2026"
        );
        assert_eq!(
            parse_ranges(&ranges_text(&[first, second]), today()),
            Ok(vec![first, second])
        );
        assert_eq!(ranges_text(&[]), "");
    }

    #[test]
    fn two_ranges_that_share_a_day_are_an_error() {
        assert_eq!(
            parse_ranges("2.5.2026-4.5.2026, 4.5.2026-6.5.2026", today()),
            Err("the ranges 2.5.2026-4.5.2026 and 4.5.2026-6.5.2026 overlap".to_owned())
        );
        assert_eq!(
            parse_ranges("2.5.2026-9.5.2026, 5.5.2026", today()),
            Err("the ranges 2.5.2026-9.5.2026 and 5.5.2026 overlap".to_owned())
        );
        parse_ranges("2.5.2026, someday", today()).unwrap_err();
    }

    #[test]
    fn two_ranges_that_touch_join() {
        assert_eq!(
            parse_ranges("2.5.2026-3.5.2026, 4.5.2026-5.5.2026", today()),
            Ok(vec![(date(2026, 5, 2), date(2026, 5, 5))])
        );
    }

    #[test]
    fn a_first_day_without_a_year_stays_before_the_last_day() {
        let today = date(2026, 12, 5);
        let read = |text| parse(text, today);
        assert_eq!(
            read("2.5.-3.5.2026"),
            Ok(Some((date(2026, 5, 2), date(2026, 5, 3))))
        );
        assert_eq!(
            read("28.12.-2.1.2026"),
            Ok(Some((date(2025, 12, 28), date(2026, 1, 2))))
        );
        read("tomorrow-3.5.2026").unwrap_err();
        read("4.5.2026-3.5.2026").unwrap_err();
    }
}
