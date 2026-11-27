//! `gt` of the Routes tab: an adventure without an outbound transport fills the search from home
//! to the start of its track, an adventure with only an outbound transport fills the search from
//! the end of its track to home, and an adventure with both selects the first one.

use jiff::civil::Time;

use crate::{
    model::{Adventure, AdventureId, Attachment, Coordinate, Direction, TrackKind},
    tui::transport::{
        app::{App, Field, Overlay, Pane, PlaceField, Target},
        when::When,
    },
};

impl App {
    /// `gt`: the search of the missing direction of `id`, the outbound trip first. With both
    /// directions, the first linked transport of `id` in the list, with the focus on the list. A
    /// search that cannot fill, for an adventure without a track, selects the first linked
    /// transport too. An open question or picker stays, and the message says how to go on.
    pub(crate) fn open_adventure(&mut self, id: AdventureId) {
        if self.adventure(id).is_none() {
            self.status.error = Some("The adventure is gone.".to_owned());
            return;
        }
        if matches!(
            self.overlay,
            Some(Overlay::Question(_) | Overlay::Places(_) | Overlay::Adventures(_))
        ) {
            "Esc closes the open dialog, then gt opens the adventure."
                .clone_into(&mut self.status.text);
            return;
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
            && self.fill_search(id, direction)
        {
            return;
        }
        self.overlay = None;
        self.cursor = self
            .order
            .iter()
            .position(|&index| self.trips[index].adventure() == Some(id))
            .map_or(0, |index| index + 1);
        self.keep_cursor_visible();
    }

    /// Fills the search of the trip of `direction` of the adventure `id` between home and its
    /// track, and gives the search the focus. A save of its result links the transport to the
    /// adventure. Without a track, an error shows and the search stays as it is.
    pub(crate) fn fill_search(&mut self, id: AdventureId, direction: Direction) -> bool {
        let Some(adventure) = self.adventure(id) else {
            return false;
        };
        let Some(point) = track_point(adventure, direction) else {
            self.status.error =
                Some("the adventure has no track: import one with i in the Routes tab".to_owned());
            return false;
        };
        let track = adventure
            .region
            .clone()
            .filter(|region| !region.trim().is_empty())
            .unwrap_or_else(|| adventure.name.clone());
        let when = When {
            arrive_by: false,
            date: match direction {
                Direction::Outbound => adventure.start_date,
                Direction::Return => adventure.end_date.or(adventure.start_date),
            },
            time: match direction {
                Direction::Outbound => Time::constant(7, 0, 0, 0),
                Direction::Return => Time::constant(15, 0, 0, 0),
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
        true
    }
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
