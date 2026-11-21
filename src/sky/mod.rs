//! The sun times and the moon phase. Pure code without network calls.

mod moon;
mod sun;

pub(crate) use moon::moon_phase;
pub(crate) use sun::{Polar, sun_times};

const SECONDS_PER_DAY: i64 = 86_400;

/// A civil date of the calendar of the place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Date {
    pub(crate) year: i32,
    pub(crate) month: u8,
    pub(crate) day: u8,
}

impl Date {
    /// Gives the callers one short way to build a date.
    pub(crate) const fn new(year: i32, month: u8, day: u8) -> Self {
        Self { year, month, day }
    }

    /// Gives the UTC Unix seconds of 00:00 of this date, as the base of the sun equations.
    pub(crate) fn midnight_unix(self) -> i64 {
        days_from_civil(self.year, self.month, self.day) * SECONDS_PER_DAY
    }
}

/// Counts the days since 1970-01-01 of a civil date (proleptic Gregorian calendar).
fn days_from_civil(year: i32, month: u8, day: u8) -> i64 {
    let year = i64::from(year) - i64::from(month <= 2);
    let era = year.div_euclid(400);
    let year_of_era = year.rem_euclid(400);
    let month = i64::from(month);
    let day_of_year = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + i64::from(day) - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn midnight_of_known_dates() {
        assert_eq!(Date::new(1970, 1, 1).midnight_unix(), 0);
        assert_eq!(Date::new(2000, 1, 6).midnight_unix(), 947_116_800);
        assert_eq!(Date::new(2026, 11, 19).midnight_unix(), 1_795_046_400);
        assert_eq!(Date::new(1969, 12, 31).midnight_unix(), -86_400);
    }
}
