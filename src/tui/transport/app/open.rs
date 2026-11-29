//! `gt` of the Routes tab: an adventure without an outbound transport fills the search from home
//! to the start of its track, an adventure with only an outbound transport fills the search from
//! the end of its track to home, and an adventure with both selects the first one. The track end
//! goes on a stop near it (`transit::stops`). The return trip arrives home by `HOME_BY` on the
//! last day: the end date of the adventure, else the day after the start.

use jiff::civil::Time;

use jiff::civil::Date;

use crate::{
    model::{Adventure, AdventureId, Attachment, Coordinate, Direction, TrackKind},
    tui::transport::{
        app::{App, Command, Field, Overlay, Pane, PlaceField, Target},
        when::When,
    },
};

/// The departure of the outbound trip on the first day.
const LEAVE_AT: Time = Time::constant(7, 0, 0, 0);
/// The latest arrival of the return trip at home on the last day.
const HOME_BY: Time = Time::constant(18, 0, 0, 0);

impl App {
    /// `gt`: the search of the missing direction of `id`, the outbound trip first. With both
    /// directions, the first linked transport of `id` in the list, with the focus on the list. A
    /// search that cannot fill, for an adventure without a track, selects the first linked
    /// transport too. An open question or picker stays, and the message says how to go on. The
    /// command asks for the stops near the track end of the search.
    pub(crate) fn open_adventure(&mut self, id: AdventureId) -> Option<Command> {
        if self.adventure(id).is_none() {
            self.status.error = Some("The adventure is gone.".to_owned());
            return None;
        }
        if matches!(
            self.overlay,
            Some(Overlay::Question(_) | Overlay::Places(_) | Overlay::Adventures(_))
        ) {
            "Esc closes the open dialog, then gt opens the adventure."
                .clone_into(&mut self.status.text);
            return None;
        }
        self.panes.show_list();
        self.pane = Pane::List;
        let missing = Direction::ALL.into_iter().find(|&direction| {
            self.attached(Attachment {
                adventure: id,
                direction,
            })
            .is_none()
        });
        if let Some(direction) = missing
            && let Some(command) = self.fill_search(id, direction)
        {
            return Some(command);
        }
        self.overlay = None;
        self.cursor = self
            .order
            .iter()
            .position(|&index| self.trips[index].adventure() == Some(id))
            .map_or(0, |index| index + 1);
        self.keep_cursor_visible();
        None
    }

    /// Fills the search of the trip of `direction` of the adventure `id` between home and its
    /// track, and gives the search the focus. A save of its result links the transport to the
    /// adventure. The command asks for the stops near the track end. Without a track, an error
    /// shows, the search stays as it is, and no command comes.
    pub(crate) fn fill_search(&mut self, id: AdventureId, direction: Direction) -> Option<Command> {
        let adventure = self.adventure(id)?;
        let Some(point) = track_point(adventure, direction) else {
            self.status.error =
                Some("the adventure has no track: import one with i in the Routes tab".to_owned());
            return None;
        };
        let track = adventure
            .region
            .clone()
            .filter(|region| !region.trim().is_empty())
            .unwrap_or_else(|| adventure.name.clone());
        let when = match direction {
            Direction::Outbound => When {
                arrive_by: false,
                date: adventure.start_date,
                time: LEAVE_AT,
            },
            Direction::Return => When {
                arrive_by: true,
                date: last_day(adventure),
                time: HOME_BY,
            },
        };
        let home = self.home().map_or_else(PlaceField::default, |home| {
            let point = Coordinate {
                latitude: home.latitude,
                longitude: home.longitude,
            };
            PlaceField::known(&home.short_name(), point)
        });
        let track_field = PlaceField::known(&track, point);
        let home_missing = home.text().is_empty();
        (self.form.from, self.form.to) = match direction {
            Direction::Outbound => (home, track_field),
            Direction::Return => (track_field, home),
        };
        self.form.when = when.text().as_str().into();
        self.form.target = Some(Target {
            attachment: Attachment {
                adventure: id,
                direction,
            },
            track,
        });
        self.form.field = match (home_missing, direction) {
            (true, Direction::Outbound) => Field::From,
            (true, Direction::Return) => Field::To,
            (false, _) => Field::When,
        };
        self.edit_search();
        let track_end = match direction {
            Direction::Outbound => Field::To,
            Direction::Return => Field::From,
        };
        Some(self.find_stops(track_end, point))
    }
}

/// The last day of the adventure: its end date, else the day after its start, an overnighter.
fn last_day(adventure: &Adventure) -> Option<Date> {
    adventure
        .end_date
        .or_else(|| adventure.start_date.and_then(|start| start.tomorrow().ok()))
}

/// The start point of the track for the outbound trip, the end point for the return trip: the
/// planned track first, else the tracked track.
pub(crate) fn track_point(adventure: &Adventure, direction: Direction) -> Option<Coordinate> {
    let track = adventure
        .track(TrackKind::Planned)
        .or_else(|| adventure.track(TrackKind::Tracked))?;
    Some(match direction {
        Direction::Outbound => track.stats.start,
        Direction::Return => track.stats.end,
    })
}
