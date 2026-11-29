//! The state of the Transport tab. Nothing here touches the terminal, the network or the disk,
//! so the tests drive it with plain values. The left pane holds the search at the top and the
//! saved transports under it. The loop hands in the adventures of the Routes tab, the places of
//! the Weather tab and the packing lists of the Gear tab at each tab change, and the session the
//! saved transports.

mod actions;
mod form;
mod open;
mod places;
mod results;
mod saved;
#[cfg(test)]
pub(crate) mod tests;

use std::cmp::Reverse;

use jiff::{Timestamp, civil::Date, tz::TimeZone};
use ratatui::layout::Rect;
use tuilibr::text_field::TextField;

pub(crate) use self::{
    form::{Field, KnownPlace, SearchForm, Target},
    places::{PLACE_PICKER_TITLE, STOP_PICKER_TITLE},
    saved::ADVENTURE_PICKER_TITLE,
};
use crate::{
    geo::search::Hit,
    model::{Adventure, AdventureId, Attachment, Coordinate, Place, Trip, TripDraft, TripId},
    transit::{Found, Search},
    tui::{
        command::CommandLine,
        frame::{Layout, Panes},
        links::{Navigate, PackingList},
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pane {
    /// The search and the saved transports.
    List,
    /// The results of the search or the legs of the selected transport.
    Detail,
}

/// What the session does after a key.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Command {
    Quit,
    /// A place name of the search: the place search of Open-Meteo in a task.
    FindPlace(String),
    /// A track end of `gt`: the stops of Transitous near `at` in a task. The answer comes back
    /// as the hits of `query`.
    FindStops {
        query: String,
        at: Coordinate,
    },
    /// Enter in the search: asks Transitous in a task.
    Search(Box<Search>),
    /// `a` on a result: saves it, linked to an adventure or alone.
    Save(Box<TripDraft>, Option<Attachment>),
    /// `y` after `x`.
    Remove(TripId),
    /// `A` with the picker and the question of the direction.
    Attach(TripId, Attachment),
    /// `A` on a linked transport.
    Detach(TripId),
    /// `od` and `ol`.
    Open(String),
    /// `gr` and `gp`.
    Navigate(Navigate),
}

/// What waits for its link until a question gets its answer: a saved transport or a result.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Pending {
    Saved(TripId),
    Result(Box<TripDraft>),
}

impl Pending {
    /// The command that links it to `attachment`.
    pub(crate) fn command(self, attachment: Attachment) -> Command {
        match self {
            Self::Saved(id) => Command::Attach(id, attachment),
            Self::Result(draft) => Command::Save(draft, Some(attachment)),
        }
    }
}

/// What a question asks.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Ask {
    /// `x`: `y` removes the transport.
    Remove(TripId),
    /// `A` after the pick of the adventure: `o` or `r` picks the direction.
    Direction(TripId, AdventureId),
    /// The direction has a transport: `y` links the new one in its place.
    Replace(Pending, Attachment),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Question {
    pub(crate) text: String,
    pub(crate) ask: Ask,
}

/// The hits of a place name of the search in the picker of `PLAN.md`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PlacePicker {
    pub(crate) field: Field,
    /// `true`: the stops near a track end, which fill the place and run no search.
    pub(crate) stops: bool,
    pub(crate) hits: Vec<Hit>,
    pub(crate) filter: TextField,
    pub(crate) cursor: usize,
}

/// The picker of `A`: the adventures for the transport `trip`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AdventurePicker {
    pub(crate) trip: TripId,
    pub(crate) filter: TextField,
    pub(crate) cursor: usize,
}

/// The place name that a task looks up, and the place of the search that waits for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Lookup {
    pub(crate) field: Field,
    pub(crate) query: String,
    /// `true`: the stops near a track end of `gt`, not a place name.
    pub(crate) stops: bool,
}

/// The itineraries of the last search, in the right pane while the search is selected.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Results {
    pub(crate) search: Search,
    pub(crate) found: Vec<Found>,
    pub(crate) cursor: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Overlay {
    Help,
    /// `s`: the line of the search takes the keys.
    Search,
    Question(Question),
    /// Several hits of a place name.
    Places(PlacePicker),
    Adventures(AdventurePicker),
    /// The command line of `:`.
    Command(CommandLine),
    /// The box of `:help`.
    Commands,
}

/// The mode block of the status bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    Normal,
    Edit,
    Confirm,
    Pick,
    /// The help screen or the box of `:help` is open.
    Help,
    /// The user types a command after `:`.
    Command,
}

impl Mode {
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Normal => "NORMAL",
            Self::Edit => "EDIT",
            Self::Confirm => "CONFIRM",
            Self::Pick => "PICK",
            Self::Help => "HELP",
            Self::Command => "COMMAND",
        }
    }
}

/// A text or an error shows in the message row until the next key.
#[derive(Debug, Default)]
pub(crate) struct Status {
    pub(crate) text: String,
    pub(crate) error: Option<String>,
}

impl Status {
    pub(crate) fn clear(&mut self) {
        self.text.clear();
        self.error = None;
    }
}

/// The areas of the last draw, for the mouse.
#[derive(Debug, Default)]
pub(crate) struct ScreenLayout {
    pub(crate) list: Rect,
    pub(crate) detail: Rect,
    /// The rows of the search at the top of the list.
    pub(crate) search: Rect,
    /// The two rows of each visible transport, by the cursor of its entry.
    pub(crate) entries: Vec<(usize, Rect)>,
    /// The row of each visible result, by its index.
    pub(crate) results: Vec<(usize, Rect)>,
}

pub(crate) struct App {
    /// The adventures of the Routes tab, in the order of their ids.
    pub(crate) adventures: Vec<Adventure>,
    /// The saved transports.
    pub(crate) trips: Vec<Trip>,
    /// The places of the Weather tab. The first starred place is home.
    pub(crate) places: Vec<Place>,
    /// The packing lists of the Gear tab. A link to a list that the Gear tab removed counts as
    /// no link.
    pub(crate) lists: Vec<PackingList>,
    /// The indices into `trips` in the order of the list: the coming transports by the
    /// departure, then the past ones, the latest first.
    pub(crate) order: Vec<usize>,
    /// 0 is the search. `n` is the transport `order[n - 1]`.
    pub(crate) cursor: usize,
    /// The first line of the transports on the screen, and the lines that the last draw had
    /// room for. The search does not scroll.
    pub(crate) scroll: usize,
    pub(crate) rows: usize,
    pub(crate) pane: Pane,
    pub(crate) form: SearchForm,
    pub(crate) results: Option<Results>,
    /// The search that a task runs now. A second search waits until it ends.
    pub(crate) searching: Option<Search>,
    /// The place name that a task looks up now.
    pub(crate) lookup: Option<Lookup>,
    /// The adventures that went away while the running search had a link to them. Its results
    /// link nothing.
    pub(crate) unlinked: Vec<AdventureId>,
    /// The hits of a place name that came while a question or the help was open. The picker
    /// opens when that overlay closes, so it never replaces a question.
    pub(crate) ready: Option<PlacePicker>,
    pub(crate) status: Status,
    pub(crate) overlay: Option<Overlay>,
    pub(crate) panes: Panes,
    /// The zone of the dates of the adventures and of the times on the screen.
    pub(crate) zone: TimeZone,
    /// The time of the order of the list and of a search without a date. A test sets a fixed
    /// time.
    pub(crate) clock: fn() -> Timestamp,
    pub(crate) layout: ScreenLayout,
}

impl App {
    /// Starts on the search, with the focus on the list.
    pub(crate) fn new(adventures: Vec<Adventure>, layout: Layout, zone: TimeZone) -> Self {
        Self {
            adventures,
            trips: Vec::new(),
            places: Vec::new(),
            lists: Vec::new(),
            order: Vec::new(),
            cursor: 0,
            scroll: 0,
            rows: 2,
            pane: Pane::List,
            form: SearchForm::default(),
            results: None,
            searching: None,
            lookup: None,
            unlinked: Vec::new(),
            ready: None,
            status: Status::default(),
            overlay: None,
            panes: Panes::new(layout, true),
            zone,
            clock: Timestamp::now,
            layout: ScreenLayout::default(),
        }
    }

    /// Takes the adventures of the Routes tab. The search, the results and the running search
    /// of an adventure that went away link nothing.
    pub(crate) fn set_adventures(&mut self, adventures: Vec<Adventure>) {
        self.adventures = adventures;
        let linked = [
            self.form.target.as_ref().map(|target| target.attachment),
            self.results
                .as_ref()
                .and_then(|results| results.search.attachment),
            self.searching.as_ref().and_then(|search| search.attachment),
        ];
        for attachment in linked.into_iter().flatten() {
            if self.adventure(attachment.adventure).is_none() {
                self.forget_adventure(attachment.adventure);
            }
        }
    }

    /// The Routes tab removed the adventure `id` or merged it into another. The search, the
    /// results and the running search drop their link to it, so a new adventure with the same
    /// id gets no transport of the old one.
    pub(crate) fn forget_adventure(&mut self, id: AdventureId) {
        let names = |attachment: Option<Attachment>| {
            attachment.is_some_and(|attachment| attachment.adventure == id)
        };
        if names(self.form.target.as_ref().map(|target| target.attachment)) {
            self.form.target = None;
        }
        if let Some(results) = &mut self.results
            && names(results.search.attachment)
        {
            results.search.attachment = None;
        }
        if names(self.searching.as_ref().and_then(|search| search.attachment))
            && !self.unlinked.contains(&id)
        {
            self.unlinked.push(id);
        }
    }

    /// Takes the saved transports, and keeps the cursor on the same transport. A removed
    /// transport leaves the cursor at its place in the list.
    pub(crate) fn set_trips(&mut self, trips: Vec<Trip>) {
        let selected = self.selected_trip().map(|trip| trip.id);
        self.trips = trips;
        self.refresh_order();
        if let Some(id) = selected {
            self.select_trip(id);
        }
    }

    /// Sorts the transports: the coming ones by the departure, then the past ones, the latest
    /// first.
    pub(crate) fn refresh_order(&mut self) {
        let now = (self.clock)();
        let (mut coming, mut past): (Vec<usize>, Vec<usize>) =
            (0..self.trips.len()).partition(|&index| self.trips[index].itinerary.departure >= now);
        coming.sort_by_key(|&index| self.trips[index].itinerary.departure);
        past.sort_by_key(|&index| Reverse(self.trips[index].itinerary.departure));
        self.order = coming.into_iter().chain(past).collect();
        self.cursor = self.cursor.min(self.order.len());
    }

    /// Puts the cursor on the transport `id`, if it exists.
    pub(crate) fn select_trip(&mut self, id: TripId) {
        if let Some(index) = self
            .order
            .iter()
            .position(|&trip| self.trips[trip].id == id)
        {
            self.cursor = index + 1;
        }
    }

    /// The transport under the cursor. `None` on the search.
    pub(crate) fn selected_trip(&self) -> Option<&Trip> {
        self.trip_at(self.cursor.checked_sub(1)?)
    }

    /// The transport of the entry `index` of `order`.
    pub(crate) fn trip_at(&self, index: usize) -> Option<&Trip> {
        self.order.get(index).and_then(|&trip| self.trips.get(trip))
    }

    /// `true` while the cursor is on the search at the top.
    pub(crate) const fn on_search(&self) -> bool {
        self.cursor == 0
    }

    /// The results while the search is selected.
    pub(crate) fn shown_results(&self) -> Option<&Results> {
        self.results.as_ref().filter(|_| self.on_search())
    }

    /// The adventure `id` of the Routes tab.
    pub(crate) fn adventure(&self, id: AdventureId) -> Option<&Adventure> {
        self.adventures.iter().find(|adventure| adventure.id == id)
    }

    /// The adventure of a linked transport. A link to an adventure that the Routes tab removed
    /// counts as no link.
    pub(crate) fn trip_adventure(&self, trip: &Trip) -> Option<&Adventure> {
        self.adventure(trip.adventure()?)
    }

    /// The transport that holds `attachment`.
    pub(crate) fn attached(&self, attachment: Attachment) -> Option<&Trip> {
        self.trips
            .iter()
            .find(|trip| trip.attachment == Some(attachment))
    }

    /// The packing list of `adventure`, read only through the shared lists of the Gear tab.
    pub(crate) fn packing_list(&self, adventure: &Adventure) -> Option<&PackingList> {
        let id = adventure.list_id?;
        self.lists.iter().find(|list| list.id == id)
    }

    /// Home: the first starred place of the Weather tab.
    pub(crate) fn home(&self) -> Option<&Place> {
        self.places.iter().find(|place| place.starred)
    }

    /// The day of a search without a date.
    pub(crate) fn today(&self) -> Date {
        (self.clock)().to_zoned_datetime(self.zone.clone()).date()
    }

    /// The mode of the status bar follows the overlay.
    pub(crate) const fn mode(&self) -> Mode {
        match self.overlay {
            None => Mode::Normal,
            Some(Overlay::Help | Overlay::Commands) => Mode::Help,
            Some(Overlay::Command(_)) => Mode::Command,
            Some(Overlay::Search) => Mode::Edit,
            Some(Overlay::Question(_)) => Mode::Confirm,
            Some(Overlay::Places(_) | Overlay::Adventures(_)) => Mode::Pick,
        }
    }

    /// `true` while the search, a question, a picker or the help takes the keys, so `H` and `L`
    /// stay in the tab.
    pub(crate) const fn takes_letters(&self) -> bool {
        self.overlay.is_some()
    }
}
