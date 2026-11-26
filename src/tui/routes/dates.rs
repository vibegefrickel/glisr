//! The dates of an adventure in the prompt of `d`: `18.5.2026` for one day and
//! `18.5.2026-20.5.2026` for several days. The empty text removes the dates.

use jiff::civil::Date;

/// The example of the errors.
const EXAMPLE: &str = "write a date as 18.5.2026 or the days as 18.5.2026-20.5.2026";

/// The first and the last day of the typed text. One day has the same first and last day. The
/// empty text gives `None`. A range whose end comes before its start is an error, because the
/// two dates can hold a typo.
pub(crate) fn parse(text: &str) -> Result<Option<(Date, Date)>, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    let (start, end) = if let Some((start, end)) = text.split_once(['-', '–']) {
        (day(start)?, day(end)?)
    } else {
        let day = day(text)?;
        (day, day)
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

/// One date: the day, the month and the year with four digits, with a dot between them.
fn day(text: &str) -> Result<Date, String> {
    let text = text.trim();
    let parts: Vec<&str> = text.split('.').map(str::trim).collect();
    let [day, month, year] = parts.as_slice() else {
        return Err(format!("\"{text}\" is no date: {EXAMPLE}"));
    };
    let digits =
        |part: &str| !part.is_empty() && part.chars().all(|character| character.is_ascii_digit());
    if !(digits(day) && digits(month) && digits(year)) || year.len() != 4 {
        return Err(format!("\"{text}\" is no date: {EXAMPLE}"));
    }
    let (Ok(day), Ok(month), Ok(year)) = (day.parse(), month.parse(), year.parse()) else {
        return Err(format!("\"{text}\" is no date: {EXAMPLE}"));
    };
    Date::new(year, month, day)
        .map_err(|_out_of_range| format!("\"{text}\" is no day of the calendar"))
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    #[test]
    fn one_day_has_the_same_first_and_last_day() {
        let may = date(2026, 5, 18);
        assert_eq!(parse("18.5.2026"), Ok(Some((may, may))));
        assert_eq!(parse("  18.05.2026 "), Ok(Some((may, may))));
    }

    #[test]
    fn a_range_gives_the_first_and_the_last_day() {
        let range = Some((date(2026, 5, 18), date(2026, 5, 20)));
        assert_eq!(parse("18.5.2026-20.5.2026"), Ok(range));
        assert_eq!(parse("18.5.2026 - 20.5.2026"), Ok(range));
        assert_eq!(parse("18.5.2026–20.5.2026"), Ok(range));
        let new_year = Some((date(2026, 12, 30), date(2027, 1, 2)));
        assert_eq!(parse("30.12.2026-2.1.2027"), Ok(new_year));
    }

    #[test]
    fn a_reversed_range_is_an_error() {
        let error = parse("20.5.2026-18.5.2026").unwrap_err();
        assert_eq!(
            error,
            "the last day 18.5.2026 comes before the first day 20.5.2026"
        );
    }

    #[test]
    fn a_bad_text_is_an_error_with_the_example() {
        for text in [
            "tomorrow",
            "18.5",
            "18.5.26",
            "18-5-2026",
            "a.b.cdef",
            "18.5.2026-",
            "+1.5.2026",
            "18.5.2026-20.5.2026-22.5.2026",
        ] {
            let error = parse(text).unwrap_err();
            assert!(error.contains("is no date"), "{text}: {error}");
        }
        let error = parse("31.2.2026").unwrap_err();
        assert_eq!(error, "\"31.2.2026\" is no day of the calendar");
        parse("300.5.2026").unwrap_err();
    }

    #[test]
    fn the_empty_text_removes_the_dates() {
        assert_eq!(parse(""), Ok(None));
        assert_eq!(parse("   "), Ok(None));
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
        assert_eq!(parse(&text(Some(start), Some(end))), Ok(Some((start, end))));
    }
}
