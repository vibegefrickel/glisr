//! The days of a second tracked file: the days that the stored track has already and the days
//! that the file adds. The question before the append and the note after the save name them.

use jiff::tz::TimeZone;

use super::draft::segment_days;
use crate::{
    model::{DateRange, joined},
    tracks::Point,
};

/// The days of the skipped and of the added segments of one file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Days {
    skipped: Group,
    added: Group,
}

/// The days of some segments, in `zone`, as joined ranges. A segment without a time has no day.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct Group {
    days: Vec<DateRange>,
    untimed: bool,
}

impl Group {
    /// The first to the last day of each segment, joined: the days that the save stores. A
    /// range keeps the text short, also for a stray time years before the trip.
    fn of(segments: &[&[Point]], zone: &TimeZone) -> Self {
        let ranges: Vec<_> = segments
            .iter()
            .map(|segment| segment_days(segment, zone))
            .collect();
        Self {
            days: joined(ranges.iter().flatten().copied().collect()),
            untimed: ranges.iter().any(Option::is_none),
        }
    }

    /// The days as a text, for example `2026-05-18 to 2026-05-19, 2026-05-23`.
    fn text(&self) -> String {
        let days = self
            .days
            .iter()
            .map(|&(first, last)| {
                if first == last {
                    first.to_string()
                } else {
                    format!("{first} to {last}")
                }
            })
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
    pub(super) fn new(skipped: &[&[Point]], added: &[&[Point]], zone: &TimeZone) -> Self {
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
    use jiff::Timestamp;

    use super::*;
    use crate::model::Coordinate;

    /// A segment with a point at each time. An empty text is a point without a time.
    fn segment(times: &[&str]) -> Vec<Point> {
        times
            .iter()
            .map(|time| Point {
                coordinate: Coordinate {
                    latitude: 50.9,
                    longitude: 10.3,
                },
                elevation: None,
                time: time.parse::<Timestamp>().ok(),
            })
            .collect()
    }

    /// The days of the skipped and of the added segments, in `zone`.
    fn days(skipped: &[Vec<Point>], added: &[Vec<Point>], zone: &TimeZone) -> Days {
        fn slices(segments: &[Vec<Point>]) -> Vec<&[Point]> {
            segments.iter().map(Vec::as_slice).collect()
        }
        Days::new(&slices(skipped), &slices(added), zone)
    }

    #[test]
    fn a_known_day_and_a_new_day_name_both() {
        let days = days(
            &[segment(&["2026-05-18T07:00:00Z"])],
            &[segment(&["2026-05-19T06:30:00Z"])],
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
    fn a_stray_time_years_before_the_trip_gives_one_range_and_no_list_of_days() {
        let days = days(
            &[],
            &[segment(&["1970-01-01T00:00:00Z", "2026-05-18T06:00:00Z"])],
            &TimeZone::UTC,
        );
        assert_eq!(
            days.note().as_deref(),
            Some("Added 1970-01-01 to 2026-05-18.")
        );
    }

    #[test]
    fn new_days_only_name_the_added_days_once_and_in_order() {
        let days = days(
            &[],
            &[
                segment(&["2026-05-20T06:00:00Z"]),
                segment(&["2026-05-19T06:30:00Z"]),
                segment(&["2026-05-19T14:00:00Z"]),
            ],
            &TimeZone::UTC,
        );
        assert_eq!(
            days.question("Coast", "days.gpx"),
            "\"Coast\" has a tracked track. Add 2026-05-19 to 2026-05-20 from days.gpx?"
        );
        assert_eq!(
            days.note().as_deref(),
            Some("Added 2026-05-19 to 2026-05-20.")
        );
    }

    #[test]
    fn a_file_without_a_time_keeps_the_question_of_the_segments() {
        let days = days(&[], &[segment(&[""])], &TimeZone::UTC);
        assert_eq!(
            days.question("Coast", "loop.gpx"),
            "\"Coast\" has a tracked track. Add the segments of loop.gpx?"
        );
        assert_eq!(days.note(), None);
    }

    #[test]
    fn segments_without_a_time_next_to_days_are_named_too() {
        let days_of = days(
            &[segment(&[""])],
            &[segment(&["2026-05-19T06:30:00Z"]), segment(&[""])],
            &TimeZone::UTC,
        );
        assert_eq!(
            days_of.note().as_deref(),
            Some(
                "Skipped the segments without a time (already in the track). Added 2026-05-19 \
                 and the segments without a time."
            )
        );
        let untimed = days(
            &[segment(&["2026-05-18T07:00:00Z"])],
            &[segment(&[""])],
            &TimeZone::UTC,
        );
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
        let days = days(&[], &[segment(&["2026-05-18T23:30:00Z"])], &zone);
        assert_eq!(days.note().as_deref(), Some("Added 2026-05-19."));
    }

    #[test]
    fn a_night_segment_names_the_days_that_the_save_stores() {
        // 21:00 to 02:00 in Berlin (UTC+2). The first point has no time, so only the later
        // points give the days, and the segment does not count as untimed.
        let zone = TimeZone::get("Europe/Berlin").unwrap();
        let night = segment(&["", "2026-05-18T19:00:00Z", "2026-05-19T00:00:00Z"]);
        let days = days(&[], std::slice::from_ref(&night), &zone);
        assert_eq!(
            days.question("Coast", "night.gpx"),
            "\"Coast\" has a tracked track. Add 2026-05-18 to 2026-05-19 from night.gpx?"
        );
        assert_eq!(
            days.note().as_deref(),
            Some("Added 2026-05-18 to 2026-05-19.")
        );
        let stored = super::super::days(&[night], &zone);
        assert_eq!(
            stored,
            [(
                jiff::civil::date(2026, 5, 18),
                jiff::civil::date(2026, 5, 19)
            )]
        );
    }
}
