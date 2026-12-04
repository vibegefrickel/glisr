//! `gt` of the Routes tab: an adventure without an outbound transport fills the search from home
//! to the start of its track, an adventure with only an outbound transport fills the search from
//! the end of its track to home, and an adventure with both selects the first one. The track end
//! goes on a stop near it (`transit::stops`). The return trip arrives home by `HOME_BY` on the
//! last day: the end date of the adventure, else the day after the start.

use jiff::civil::{Date, Time};
use tuilibr::{
    text_field::TextField,
    time::{Anchor, Spoken},
};

use crate::{
    model::{Adventure, AdventureId, Attachment, Coordinate, Direction, TrackKind},
    tui::transport::{
        app::{App, Command, Field, KnownPlace, Overlay, Pane, Target, form::same_words},
        when::LEAVE_AT,
    },
};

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

    /// Fills both fields of the search of the trip of `direction` of the adventure `id` between
    /// home and its track, and gives the line the focus. The outbound trip starts at home and
    /// goes to the track. The return trip starts at the track end, and the line holds home and
    /// the time. Both fields stay editable. A
    /// save of its result links the transport to the adventure. The command asks for the stops
    /// near the track end. Without a track, an error shows, the search stays as it is, and no
    /// command comes. A name with a date or a time does not read back, and an error says so.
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
        let (anchor, date, time) = match direction {
            Direction::Outbound => (Anchor::At, adventure.start_date, LEAVE_AT),
            Direction::Return => (Anchor::By, last_day(adventure), HOME_BY),
        };
        let track_place = KnownPlace {
            text: track.clone(),
            point,
        };
        let (start, destination) = match direction {
            Direction::Outbound => (self.home_place(), Some(track_place)),
            Direction::Return => (Some(track_place), self.home_place()),
        };
        let spoken = Spoken {
            date,
            time: Some(time),
            anchor,
            rest: destination
                .as_ref()
                .map_or_else(String::new, |place| place.text.clone()),
        };
        self.form.line = spoken.text(self.today()).as_str().into();
        let read = self.read_line().map(|(read, _)| read.rest);
        if !read.is_ok_and(|rest| same_words(&rest, &spoken.rest)) {
            self.status.error = Some(format!(
                "the name \"{}\" holds a date or a time: edit the line, then press Enter. The \
                 save links no adventure.",
                spoken.rest
            ));
        }
        self.form.from = start
            .as_ref()
            .map_or_else(TextField::default, |start| start.text.as_str().into());
        self.form.start = start;
        self.form.known = destination;
        self.form.focus = Field::To;
        self.form.target = Some(Target {
            attachment: Attachment {
                adventure: id,
                direction,
            },
            track,
        });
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
