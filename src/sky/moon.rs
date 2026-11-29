//! The age and the phase of the moon, from a known new moon and the mean synodic month.

use super::SECONDS_PER_DAY;
use tuilibr::cells;

/// The new moon of 2000-01-06 18:14 UTC as UTC Unix seconds.
const REFERENCE_NEW_MOON: i64 = 947_182_440;
/// The mean length of the synodic month in days.
const SYNODIC_MONTH: f64 = 29.530_588;

/// One of the 8 phases, each one eighth of the month wide and centred on its point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Phase {
    New,
    WaxingCrescent,
    FirstQuarter,
    WaxingGibbous,
    Full,
    WaningGibbous,
    LastQuarter,
    WaningCrescent,
}

impl Phase {
    const ALL: [Self; 8] = [
        Self::New,
        Self::WaxingCrescent,
        Self::FirstQuarter,
        Self::WaxingGibbous,
        Self::Full,
        Self::WaningGibbous,
        Self::LastQuarter,
        Self::WaningCrescent,
    ];

    /// Gives the Nerd Font weather glyph of the phase.
    pub(crate) const fn glyph(self) -> char {
        match self {
            Self::New => '\u{e38d}',
            Self::WaxingCrescent => '\u{e390}',
            Self::FirstQuarter => '\u{e394}',
            Self::WaxingGibbous => '\u{e397}',
            Self::Full => '\u{e39b}',
            Self::WaningGibbous => '\u{e39e}',
            Self::LastQuarter => '\u{e3a2}',
            Self::WaningCrescent => '\u{e3a5}',
        }
    }

    /// Gives the English name that the sun row shows.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::New => "New moon",
            Self::WaxingCrescent => "Waxing crescent",
            Self::FirstQuarter => "First quarter",
            Self::WaxingGibbous => "Waxing gibbous",
            Self::Full => "Full moon",
            Self::WaningGibbous => "Waning gibbous",
            Self::LastQuarter => "Last quarter",
            Self::WaningCrescent => "Waning crescent",
        }
    }
}

/// Gives the days since the last new moon, from 0 up to the synodic month.
pub(crate) fn moon_age(unix_seconds: i64) -> f64 {
    let days = (unix_seconds - REFERENCE_NEW_MOON) as f64 / SECONDS_PER_DAY as f64;
    days.rem_euclid(SYNODIC_MONTH)
}

/// Gives the phase of the moon at an instant.
pub(crate) fn moon_phase(unix_seconds: i64) -> Phase {
    let eighths = moon_age(unix_seconds) / SYNODIC_MONTH * 8.0;
    Phase::ALL[cells::trunc_to_usize(eighths + 0.5) % 8]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sky::midnight_unix;

    fn noon(year: i16, month: i8, day: i8) -> i64 {
        midnight_unix(jiff::civil::date(year, month, day)) + 12 * 3600
    }

    #[test]
    fn phases_of_november_2026() {
        let cases = [
            ((2026, 11, 9), Phase::New),
            ((2026, 11, 17), Phase::FirstQuarter),
            ((2026, 11, 19), Phase::WaxingGibbous),
            ((2026, 11, 20), Phase::WaxingGibbous),
            ((2026, 11, 21), Phase::WaxingGibbous),
            ((2026, 11, 24), Phase::Full),
        ];
        for ((year, month, day), expected) in cases {
            assert_eq!(
                moon_phase(noon(year, month, day)),
                expected,
                "{year}-{month}-{day}"
            );
        }
    }

    #[test]
    fn age_on_the_nineteenth_is_about_nine_and_a_half_days() {
        let age = moon_age(noon(2026, 11, 19));
        assert!((age - 9.6).abs() < 0.2, "age {age}");
    }

    #[test]
    fn age_before_the_reference_wraps() {
        let age = moon_age(REFERENCE_NEW_MOON - SECONDS_PER_DAY);
        assert!((age - (SYNODIC_MONTH - 1.0)).abs() < 1e-9);
        assert_eq!(moon_phase(REFERENCE_NEW_MOON), Phase::New);
    }

    #[test]
    fn waning_phases_follow_the_full_moon() {
        let full = noon(2026, 11, 24);
        let day = SECONDS_PER_DAY;
        assert_eq!(moon_phase(full + 3 * day), Phase::WaningGibbous);
        assert_eq!(moon_phase(full + 7 * day), Phase::LastQuarter);
        assert_eq!(moon_phase(full + 11 * day), Phase::WaningCrescent);
        assert_eq!(moon_phase(full - 11 * day), Phase::WaxingCrescent);
    }

    #[test]
    fn glyphs_and_names_match_the_table() {
        let codes = [
            0xe38d, 0xe390, 0xe394, 0xe397, 0xe39b, 0xe39e, 0xe3a2, 0xe3a5,
        ];
        let names = [
            "New moon",
            "Waxing crescent",
            "First quarter",
            "Waxing gibbous",
            "Full moon",
            "Waning gibbous",
            "Last quarter",
            "Waning crescent",
        ];
        for (index, phase) in Phase::ALL.into_iter().enumerate() {
            assert_eq!(phase.glyph() as u32, codes[index]);
            assert_eq!(phase.name(), names[index]);
        }
    }
}
