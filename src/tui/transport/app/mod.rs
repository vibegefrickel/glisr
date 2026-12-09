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

use crossterm::event::KeyEvent;
use jiff::{Timestamp, civil::Date, tz::TimeZone};
use ratatui::layout::Rect;
use tuilibr::{text_field::TextField, time::Spoken};

pub(crate) use self::{
    form::{Field, KnownPlace, SearchForm, Target},
    places::{PLACE_PICKER_TITLE, STOP_PICKER_TITLE},
    saved::ADVENTURE_PICKER_TITLE,
};
use crate::{
    config::TransportConfig,
    geo::search::Hit,
    model::{
        Adventure, AdventureId, Coordinate, Direction, Place, Transport, TransportId, Trip,
        TripDraft, Way,
    },
    transit::{Found, Search},
    tui::{
        command::CommandLine,
        frame::{Layout, Panes},
        links::{Navigate, PackingList},
        sources,
        transport::keys::KeyMap,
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
    /// A place name of the search: the geocoder of Transitous in a task.
    FindPlace(String),
    /// A track end of `gt`: the stops of Transitous near `at` in a task. The answer comes back
    /// as the hits of `query`.
    FindStops {
        query: String,
        at: Coordinate,
    },
    /// Enter in the search: asks Transitous in a task.
    Search(Box<Search>),
    /// `a` on a result: saves it as the way there of a new transport, linked to an adventure or
    /// alone, or as the way back of a transport. The date and the time of a way back come from
    /// a search there and back: the save of the way there searches it at once.
    Save(Box<TripDraft>, Option<Way>, Option<Spoken>),
    /// `y` after `x`.
    Remove(TransportId),
    /// `A` with the picker.
    Link(TransportId, AdventureId),
    /// `A` on a linked transport.
    Unlink(TransportId),
    /// `od` and `ol`.
    Open(String),
    /// `gr` and `gp`.
    Navigate(Navigate),
}

/// What a question asks.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Ask {
    /// `x`: `y` removes the transport.
    Remove(TransportId),
    /// The adventure has a transport, or the transport has a way back: `y` runs the command
    /// that replaces it.
    Replace(Box<Command>),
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

/// The picker of `A`: the adventures for the transport `transport`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AdventurePicker {
    pub(crate) transport: TransportId,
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
    /// Every connection of the three pages of the search, for the neighbours of a save.
    pub(crate) all: Vec<Found>,
    pub(crate) cursor: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Overlay {
    /// The help screen with the keys.
    Help,
    /// The second page of the help: the data sources.
    Sources,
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
    /// The key map with the first key of a pair, for the hint in the status bar.
    pub(crate) keys: KeyMap,
    /// The adventures of the Routes tab, in the order of their ids.
    pub(crate) adventures: Vec<Adventure>,
    /// The saved transports.
    pub(crate) transports: Vec<Transport>,
    /// The places of the Weather tab. The first starred place is home.
    pub(crate) places: Vec<Place>,
    /// The packing lists of the Gear tab. A link to a list that the Gear tab removed counts as
    /// no link.
    pub(crate) lists: Vec<PackingList>,
    /// The indices into `transports` in the order of the list: the coming transports by the
    /// departure of the way there, then the past ones, the latest first.
    pub(crate) order: Vec<usize>,
    /// 0 is the search. `n` is the transport `order[n - 1]`.
    pub(crate) cursor: usize,
    /// The box of the selected transport in the right pane, for `od`.
    pub(crate) way: Direction,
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
    /// The transports that went away while the running search looked for their way back. Its
    /// results save a new transport, so SQLite cannot give the way back to a reused id.
    pub(crate) gone_backs: Vec<TransportId>,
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
    /// The tickets of the traveller, for the bahn.de link of `od`.
    pub(crate) fares: TransportConfig,
}

impl App {
    /// Starts on the search, with the focus on the list.
    pub(crate) fn new(adventures: Vec<Adventure>, layout: Layout, zone: TimeZone) -> Self {
        Self {
            keys: KeyMap::default(),
            adventures,
            transports: Vec::new(),
            places: Vec::new(),
            lists: Vec::new(),
            order: Vec::new(),
            cursor: 0,
            way: Direction::Outbound,
            scroll: 0,
            rows: 2,
            pane: Pane::List,
            form: SearchForm::default(),
            results: None,
            searching: None,
            lookup: None,
            unlinked: Vec::new(),
            gone_backs: Vec::new(),
            ready: None,
            status: Status::default(),
            overlay: None,
            panes: Panes::new(layout, true),
            zone,
            fares: TransportConfig::default(),
            clock: Timestamp::now,
            layout: ScreenLayout::default(),
        }
    }

    /// Takes the adventures of the Routes tab. The search, the results and the running search
    /// of an adventure that went away or changed its name link nothing. Another process can
    /// remove the adventure, and SQLite then gives its id to the next new one. A rename in
    /// glisr also drops the link, which saves the transport without a link and never to the
    /// wrong adventure.
    pub(crate) fn set_adventures(&mut self, adventures: Vec<Adventure>) {
        let old = std::mem::replace(&mut self.adventures, adventures);
        let name = |list: &[Adventure], id: AdventureId| {
            list.iter()
                .find(|adventure| adventure.id == id)
                .map(|adventure| adventure.name.clone())
        };
        let linked = [
            self.form.target.as_ref().map(|target| target.way),
            self.results.as_ref().and_then(|results| results.search.way),
            self.searching.as_ref().and_then(|search| search.way),
        ];
        for way in linked.into_iter().flatten() {
            if let Way::There(id) = way
                && (self.adventure(id).is_none() || name(&self.adventures, id) != name(&old, id))
            {
                self.forget_adventure(id);
            }
        }
    }

    /// The Routes tab removed the adventure `id` or merged it into another. The search, the
    /// results and the running search of its way there drop their link to it, so a new
    /// adventure with the same id gets no transport of the old one. A way back stays, because
    /// its transport stays.
    pub(crate) fn forget_adventure(&mut self, id: AdventureId) {
        let names = |way: Option<Way>| way == Some(Way::There(id));
        if names(self.form.target.as_ref().map(|target| target.way)) {
            self.form.target = None;
        }
        if let Some(results) = &mut self.results
            && names(results.search.way)
        {
            results.search.way = None;
        }
        if names(self.searching.as_ref().and_then(|search| search.way))
            && !self.unlinked.contains(&id)
        {
            self.unlinked.push(id);
        }
    }

    /// Takes the saved transports, and keeps the cursor on the same transport. A removed
    /// transport leaves the cursor at its place in the list. The search and the results of the
    /// way back of a removed transport save a new transport, so SQLite cannot give the way
    /// back to a new transport with the reused id.
    pub(crate) fn set_transports(&mut self, transports: Vec<Transport>) {
        let selected = self.selected_transport().map(|transport| transport.id);
        self.transports = transports;
        let gone =
            |way: Option<Way>| matches!(way, Some(Way::Back(id)) if self.transport(id).is_none());
        let target_gone = gone(self.form.target.as_ref().map(|target| target.way));
        let results_gone = gone(self.results.as_ref().and_then(|results| results.search.way));
        if let Some(Way::Back(id)) = self.searching.as_ref().and_then(|search| search.way)
            && self.transport(id).is_none()
            && !self.gone_backs.contains(&id)
        {
            self.gone_backs.push(id);
        }
        if target_gone {
            self.form.target = None;
        }
        if results_gone && let Some(results) = &mut self.results {
            results.search.way = None;
        }
        self.refresh_order();
        if let Some(id) = selected {
            self.select_transport(id);
        }
    }

    /// Sorts the transports by the departure of the way there: the coming ones first, then the
    /// past ones, the latest first.
    pub(crate) fn refresh_order(&mut self) {
        let now = (self.clock)();
        let departure = |index: usize| self.transports[index].there.itinerary.departure;
        let (mut coming, mut past): (Vec<usize>, Vec<usize>) =
            (0..self.transports.len()).partition(|&index| departure(index) >= now);
        coming.sort_by_key(|&index| departure(index));
        past.sort_by_key(|&index| Reverse(departure(index)));
        self.order = coming.into_iter().chain(past).collect();
        self.cursor = self.cursor.min(self.order.len());
    }

    /// Puts the cursor on the transport `id`, if it exists.
    pub(crate) fn select_transport(&mut self, id: TransportId) {
        if let Some(index) = self
            .order
            .iter()
            .position(|&index| self.transports[index].id == id)
        {
            self.cursor = index + 1;
        }
    }

    /// The transport under the cursor. `None` on the search.
    pub(crate) fn selected_transport(&self) -> Option<&Transport> {
        self.transport_at(self.cursor.checked_sub(1)?)
    }

    /// The selected way of the selected transport: the box of `j` and `k` in the right pane.
    pub(crate) fn selected_way(&self) -> Option<&Trip> {
        let transport = self.selected_transport()?;
        Some(transport.way(self.way).unwrap_or(&transport.there))
    }

    /// The transport of the entry `index` of `order`.
    pub(crate) fn transport_at(&self, index: usize) -> Option<&Transport> {
        self.order
            .get(index)
            .and_then(|&index| self.transports.get(index))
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
    pub(crate) fn transport_adventure(&self, transport: &Transport) -> Option<&Adventure> {
        self.adventure(transport.adventure?)
    }

    /// The transport of the adventure `id`.
    pub(crate) fn transport_of(&self, id: AdventureId) -> Option<&Transport> {
        self.transports
            .iter()
            .find(|transport| transport.adventure == Some(id))
    }

    /// The transport `id`.
    pub(crate) fn transport(&self, id: TransportId) -> Option<&Transport> {
        self.transports.iter().find(|transport| transport.id == id)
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

    /// The key on the help: `?` or Tab on the keys shows the data sources, any other key
    /// closes the help.
    pub(crate) fn help_key(&mut self, key: &KeyEvent) {
        let turns = self.overlay == Some(Overlay::Help) && sources::turns_page(key);
        self.overlay = turns.then_some(Overlay::Sources);
    }

    /// The mode of the status bar follows the overlay.
    pub(crate) const fn mode(&self) -> Mode {
        match self.overlay {
            None => Mode::Normal,
            Some(Overlay::Help | Overlay::Sources | Overlay::Commands) => Mode::Help,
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
