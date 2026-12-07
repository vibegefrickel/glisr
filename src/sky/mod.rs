//! The sun times and the moon phase. Pure code without network calls.

mod moon;
mod sun;

pub(crate) use moon::moon_phase;
pub(crate) use sun::{Polar, sun_text, sun_times};

use jiff::civil::Date;

const SECONDS_PER_DAY: i64 = 86_400;

/// Gives the UTC Unix seconds of 00:00 of `date`, as the base of the sun equations.
fn midnight_unix(date: Date) -> i64 {
    date.duration_since(jiff::civil::date(1970, 1, 1)).as_secs()
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    #[test]
    fn midnight_of_known_dates() {
        assert_eq!(midnight_unix(date(1970, 1, 1)), 0);
        assert_eq!(midnight_unix(date(2000, 1, 6)), 947_116_800);
        assert_eq!(midnight_unix(date(2026, 11, 19)), 1_795_046_400);
        assert_eq!(midnight_unix(date(1969, 12, 31)), -86_400);
    }
}
