//! The days of a second tracked file: the days that the stored track has already and the days
//! that the file adds. The question before the append and the note after the save name them.

use jiff::{Timestamp, civil::Date, tz::TimeZone};

/// The days of the skipped and of the added segments of one file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Days {
    skipped: Group,
    added: Group,
}

/// The days of some segments, in `zone`, without repeats. A segment without a time has no day.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct Group {
    days: Vec<Date>,
    untimed: bool,
}

impl Group {
    /// The days of the first times of the segments.
    fn of(starts: &[Option<Timestamp>], zone: &TimeZone) -> Self {
        let mut days: Vec<Date> = starts
            .iter()
            .flatten()
            .map(|start| start.to_zoned_datetime(zone.clone()).date())
            .collect();
        days.sort_unstable();
        days.dedup();
        Self {
            days,
            untimed: starts.iter().any(Option::is_none),
        }
    }

    /// The days as a text, for example `2026-05-18, 2026-05-19`.
    fn text(&self) -> String {
        let days = self
            .days
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(", ");
        match (days.is_empty(), self.untimed) {
            (true, _) => "the segments without a time".to_owned(),
            (false, false) => days,
            (false, true) => format!("{days} and the segments without a time"),
        }
    }

    const fn is_empty(&self) -> bool {
        self.days.is_empty() && !self.untimed
    }
}

impl Days {
    /// The days of the segments that the import skips and of the segments that it adds.
    pub(super) fn new(
        skipped: &[Option<Timestamp>],
        added: &[Option<Timestamp>],
        zone: &TimeZone,
    ) -> Self {
        Self {
            skipped: Group::of(skipped, zone),
            added: Group::of(added, zone),
        }
    }

    /// The question before the append. A file without a time keeps the question of the
    /// segments, because it has no day to name.
    pub(super) fn question(&self, adventure: &str, file: &str) -> String {
        let has = if self.skipped.is_empty() {
            "a tracked track.".to_owned()
        } else {
            format!("{} already.", self.skipped.text())
        };
        let add = if self.added.days.is_empty() {
            format!("the segments of {file}")
        } else {
            format!("{} from {file}", self.added.text())
        };
        format!("\"{adventure}\" has {has} Add {add}?")
    }

    /// The note after the save, for example `Skipped 2026-05-18 (already in the track). Added
    /// 2026-05-19.` `None` when the file skips nothing and has no time.
    pub(super) fn note(&self) -> Option<String> {
        if self.skipped.is_empty() && self.added.days.is_empty() {
            return None;
        }
        let added = format!("Added {}.", self.added.text());
        if self.skipped.is_empty() {
            return Some(added);
        }
        Some(format!(
            "Skipped {} (already in the track). {added}",
            self.skipped.text()
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn time(text: &str) -> Option<Timestamp> {
        text.parse().ok()
    }

    #[test]
    fn a_known_day_and_a_new_day_name_both() {
        let days = Days::new(
            &[time("2026-05-18T07:00:00Z")],
            &[time("2026-05-19T06:30:00Z")],
            &TimeZone::UTC,
        );
        assert_eq!(
            days.question("Coast", "days.gpx"),
            "\"Coast\" has 2026-05-18 already. Add 2026-05-19 from days.gpx?"
        );
        assert_eq!(
            days.note().as_deref(),
            Some("Skipped 2026-05-18 (already in the track). Added 2026-05-19.")
        );
    }

    #[test]
    fn new_days_only_name_the_added_days_once_and_in_order() {
        let days = Days::new(
            &[],
            &[
                time("2026-05-20T06:00:00Z"),
                time("2026-05-19T06:30:00Z"),
                time("2026-05-19T14:00:00Z"),
            ],
            &TimeZone::UTC,
        );
        assert_eq!(
            days.question("Coast", "days.gpx"),
            "\"Coast\" has a tracked track. Add 2026-05-19, 2026-05-20 from days.gpx?"
        );
        assert_eq!(
            days.note().as_deref(),
            Some("Added 2026-05-19, 2026-05-20.")
        );
    }

    #[test]
    fn a_file_without_a_time_keeps_the_question_of_the_segments() {
        let days = Days::new(&[], &[None], &TimeZone::UTC);
        assert_eq!(
            days.question("Coast", "loop.gpx"),
            "\"Coast\" has a tracked track. Add the segments of loop.gpx?"
        );
        assert_eq!(days.note(), None);
    }

    #[test]
    fn segments_without_a_time_next_to_days_are_named_too() {
        let days = Days::new(
            &[None],
            &[time("2026-05-19T06:30:00Z"), None],
            &TimeZone::UTC,
        );
        assert_eq!(
            days.note().as_deref(),
            Some(
                "Skipped the segments without a time (already in the track). Added 2026-05-19 \
                 and the segments without a time."
            )
        );
        let untimed = Days::new(&[time("2026-05-18T07:00:00Z")], &[None], &TimeZone::UTC);
        assert_eq!(
            untimed.question("Coast", "loop.gpx"),
            "\"Coast\" has 2026-05-18 already. Add the segments of loop.gpx?"
        );
        assert_eq!(
            untimed.note().as_deref(),
            Some("Skipped 2026-05-18 (already in the track). Added the segments without a time.")
        );
    }

    #[test]
    fn the_day_of_a_segment_is_in_the_zone() {
        let zone = TimeZone::get("Europe/Berlin").unwrap();
        let days = Days::new(&[], &[time("2026-05-18T23:30:00Z")], &zone);
        assert_eq!(days.note().as_deref(), Some("Added 2026-05-19."));
    }
}
