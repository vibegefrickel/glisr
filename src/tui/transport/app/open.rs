//! `gt` of the Routes tab and `R`. An adventure without a transport fills the search of the way
//! there, from home to the start of its track. An adventure with a transport without a way back
//! does what `R` does, and an adventure with both ways selects its transport. `R` fills the
//! search of the way back from the destination of the way there to its origin. With an
//! adventure, the way back arrives home by `HOME_BY` on the last day: the end date of the
//! adventure, else the day after the start. Without one, it departs at the first full hour
//! after the arrival. The track start goes on a stop near it (`transit::stops`).

use jiff::civil::{Date, Time};
use tuilibr::{
    text_field::TextField,
    time::{Anchor, Spoken},
};

use crate::{
    model::{Adventure, AdventureId, Coordinate, TransportId, Way},
    tui::transport::{
        app::{App, Command, Field, KnownPlace, Overlay, Pane, Target, form::same_words},
        when::{self, LEAVE_AT, hour_after},
    },
};

/// The latest arrival of the way back at home on the last day.
const HOME_BY: Time = Time::constant(18, 0, 0, 0);

impl App {
    /// `gt`: the search of the way there of `id`, else the search of its way back, else its
    /// transport in the list, with the focus on the list. An open question or picker stays,
    /// and the message says how to go on. The command asks for the stops near the track start.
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
        let Some(transport) = self.transport_of(id) else {
            let command = self.fill_way_there(id);
            if command.is_none() {
                self.overlay = None;
                self.cursor = 0;
                self.keep_cursor_visible();
            }
            return command;
        };
        let transport = transport.id;
        if self
            .transport(transport)
            .is_some_and(|transport| transport.back.is_none())
            && self.search_back(transport, None)
        {
            return None;
        }
        self.overlay = None;
        self.select_transport(transport);
        self.keep_cursor_visible();
        None
    }

    /// `R`: the search of the way back of the selected transport.
    pub(super) fn back_key(&mut self) {
        let Some(id) = self.selected_transport().map(|transport| transport.id) else {
            "Select a saved transport first: j k move the cursor".clone_into(&mut self.status.text);
            return;
        };
        self.search_back(id, None);
    }

    /// Fills the search of the way back of the transport `id`: from the destination of the way
    /// there to its origin, with the points of the stops at both ends, at the date and the time
    /// of `back`, else of the adventure or of the arrival. A day before today drops. Both fields
    /// stay editable, and a save of its result becomes the way back. `false` without the
    /// transport.
    pub(crate) fn search_back(&mut self, id: TransportId, back: Option<&Spoken>) -> bool {
        let Some(transport) = self.transport(id) else {
            return false;
        };
        let there = &transport.there;
        let (date, time, anchor) = if let Some(back) = back {
            (back.date, back.time, back.anchor)
        } else if let Some(adventure) = self.transport_adventure(transport) {
            let departed = there
                .itinerary
                .departure
                .to_zoned_datetime(self.zone.clone());
            (
                last_day(adventure, departed.date()),
                Some(HOME_BY),
                Anchor::By,
            )
        } else {
            let (date, time) = hour_after(there.itinerary.arrival, &self.zone);
            (Some(date), Some(time), Anchor::At)
        };
        // A day before today drops, so the way back of a past trip searches from today.
        let date = date.filter(|&day| day >= self.today());
        let place = |text: &str, point: Option<Coordinate>| {
            point.map(|point| KnownPlace {
                text: text.to_owned(),
                point,
            })
        };
        let start = place(
            &there.destination,
            there.itinerary.legs.last().and_then(|leg| leg.to.point),
        );
        let destination = place(
            &there.origin,
            there.itinerary.legs.first().and_then(|leg| leg.from.point),
        );
        let spoken = Spoken {
            date,
            time,
            anchor,
            rest: there.origin.clone(),
        };
        self.form.from = there.destination.as_str().into();
        self.form.line = spoken.text(self.today()).as_str().into();
        self.form.start = start;
        self.form.known = destination;
        self.form.focus = Field::To;
        self.form.target = Some(Target {
            way: Way::Back(id),
            track: String::new(),
        });
        self.lookup = None;
        self.edit_search();
        true
    }

    /// Fills both fields of the search of the way there of the adventure `id`, from home to the
    /// start of its track, and gives the line the focus. Both fields stay editable. A save of
    /// its result makes a transport of the adventure. The command asks for the stops near the
    /// track start. Without a track, an error shows, the search stays as it is, and no command
    /// comes. A name with a date or a time does not read back, and an error says so.
    pub(crate) fn fill_way_there(&mut self, id: AdventureId) -> Option<Command> {
        let adventure = self.adventure(id)?;
        let Some(point) = adventure.plan_track().map(|track| track.stats.start) else {
            self.status.error = Some(
                "the adventure has no track: import one with :import in the Routes tab".to_owned(),
            );
            return None;
        };
        let track = adventure
            .region
            .clone()
            .filter(|region| !region.trim().is_empty())
            .unwrap_or_else(|| adventure.name.clone());
        // A later trip departs at `LEAVE_AT` on its first day. A trip that starts today departs
        // now, because 07:00 can be past. A past trip and a trip without dates search from
        // today at `LEAVE_AT`, because Transitous has no connections for the past.
        let today = self.today();
        let (date, time) = match adventure.range_on(today).map(|(start, _)| start) {
            Some(start) if start > today => (Some(start), Some(LEAVE_AT)),
            Some(start) if start == today => (None, None),
            _ => (None, Some(LEAVE_AT)),
        };
        let spoken = Spoken {
            date,
            time,
            anchor: Anchor::At,
            rest: track.clone(),
        };
        self.form.line = spoken.text(self.today()).as_str().into();
        let read = when::parse(self.form.line.text(), self.today()).map(|read| read.rest);
        if !read.is_ok_and(|rest| same_words(&rest, &spoken.rest)) {
            self.status.error = Some(format!(
                "the name \"{}\" holds a date or a time: edit the line, then press Enter. The \
                 save links no adventure.",
                spoken.rest
            ));
        }
        let start = self.home_place();
        self.form.from = start
            .as_ref()
            .map_or_else(TextField::default, |start| start.text.as_str().into());
        self.form.start = start;
        self.form.known = Some(KnownPlace {
            text: track.clone(),
            point,
        });
        self.form.focus = Field::To;
        self.form.target = Some(Target {
            way: Way::There(id),
            track,
        });
        self.edit_search();
        Some(self.find_stops(Field::To, point))
    }
}

/// The last day of the part that the way there leaves for (`Adventure::range_on` of its
/// departure day), else the day after the start, an overnighter. The departure, not today,
/// picks the part, so a way back after the trip does not take the end of a later part.
fn last_day(adventure: &Adventure, departure: Date) -> Option<Date> {
    match adventure.range_on(departure) {
        Some((_, end)) if adventure.end_date.is_some() => Some(end),
        _ => adventure.start_date.and_then(|start| start.tomorrow().ok()),
    }
}
