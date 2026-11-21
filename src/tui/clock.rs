//! The time of a draw and the zone of the computer, shared by the tabs.

use jiff::{Timestamp, tz::TimeZone};

/// The time of a draw and the zone of the computer, so a test draws a fixed minute.
#[derive(Debug, Clone)]
pub(crate) struct Clock {
    pub(crate) now: Timestamp,
    pub(crate) zone: TimeZone,
}

impl Clock {
    /// The clock of the computer.
    pub(crate) fn system() -> Self {
        Self {
            now: Timestamp::now(),
            zone: TimeZone::system(),
        }
    }
}
