//! The state of the Transport tab. Nothing here touches the terminal, the network or the disk,
//! so the tests drive it with plain values. The loop hands in the adventures of the Routes tab
//! and the places of the Weather tab at each tab change, and the session the stored trips. The
//! list shows only the adventures with transport: the stored trips.

mod actions;
mod add;

pub(crate) use add::ADVENTURE_PICKER_TITLE;
mod search;
#[cfg(test)]
pub(crate) mod tests;

use std::cmp::Reverse;

use jiff::tz::TimeZone;
use ratatui::layout::Rect;
use tuilibr::text_field::TextField;

use crate::{
    model::{
        Adventure, AdventureId, Direction, Place, Status as AdventureStatus, TrackKind, Trip,
        TripDraft,
    },
    transit::{Found, Search},
    tui::{
        command::CommandLine,
        frame::{Layout, Panes},
        links::{Navigate, PackingList},
        transport::when::When,
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pane {
    Adventures,
    Trips,
}

/// What the session does after a key.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Command {
    Quit,
    /// `f`: asks Transitous in a task.
    Search(Box<Search>),
    /// Enter in the picker: stores the trip of one direction.
    Save(AdventureId, Box<TripDraft>),
    /// `y` after `x`.
    Remove(AdventureId, Direction),
    /// `od` and `ol`.
    Open(String),
    /// `gr`.
    Navigate(Navigate),
}

/// The prompt of `f`: first the time, then the home place when no place has a star.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PromptKind {
    Time(Direction),
    Home(Direction, When),
}

impl PromptKind {
    /// The text in front of the field.
    pub(crate) const fn label(&self) -> &'static str {
        match self {
            Self::Time(Direction::Outbound) => "outbound, d 7:00 or a 10:00: ",
            Self::Time(Direction::Return) => "return, d 15:00 or a 18:00: ",
            Self::Home(..) => "home, a place of Weather or lat, lon: ",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Prompt {
    pub(crate) kind: PromptKind,
    pub(crate) field: TextField,
}

/// The question of `x`: `y` removes the trip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Question {
    pub(crate) text: String,
    pub(crate) adventure: AdventureId,
    pub(crate) direction: Direction,
}

/// The itineraries of a search in the picker of `PLAN.md`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TripPicker {
    pub(crate) search: Search,
    pub(crate) found: Vec<Found>,
    pub(crate) filter: TextField,
    pub(crate) cursor: usize,
}

/// The picker of `a`: the adventures without transport.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct AdventurePicker {
    pub(crate) filter: TextField,
    pub(crate) cursor: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Overlay {
    Help,
    Prompt(Prompt),
    Question(Question),
    Picker(TripPicker),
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
    pub(crate) adventures: Rect,
    pub(crate) trips: Rect,
    /// The two rows of each visible entry, by the index into `order`.
    pub(crate) entries: Vec<(usize, Rect)>,
    /// The box of each direction.
    pub(crate) boxes: Vec<(Direction, Rect)>,
}

pub(crate) struct App {
    /// The adventures of the Routes tab, in the order of their ids.
    pub(crate) adventures: Vec<Adventure>,
    /// The stored trips. A trip of an adventure that the Routes tab removed does not show.
    pub(crate) trips: Vec<Trip>,
    /// The places of the Weather tab. The first starred place is home.
    pub(crate) places: Vec<Place>,
    /// The indices into `adventures` in the order of the list: the planned group first. Only
    /// the adventures with transport and the adventure of a running flow of `a` or `gt` show.
    pub(crate) order: Vec<usize>,
    /// The adventure without transport that `a` or `gt` picked. It shows in the list until the
    /// cursor, Esc or a tab change leaves it.
    pub(crate) pending: Option<AdventureId>,
    /// The planned adventures at the start of `order`.
    pub(crate) planned: usize,
    pub(crate) cursor: usize,
    /// The first line of the list on the screen, and the lines that the last draw had room for.
    pub(crate) scroll: usize,
    pub(crate) rows: usize,
    pub(crate) pane: Pane,
    /// The box under the cursor: the outbound trip or the return trip.
    pub(crate) direction: Direction,
    pub(crate) status: Status,
    pub(crate) overlay: Option<Overlay>,
    pub(crate) panes: Panes,
    /// The search that a task runs now. A second `f` waits until it ends.
    pub(crate) searching: Option<Search>,
    /// The results of a search that ended while a question or the help was open. The picker
    /// opens when that overlay closes, so it never replaces a question.
    pub(crate) ready: Option<TripPicker>,
    /// The packing lists of the Gear tab. The loop hands them in. A link to a list that the
    /// Gear tab removed counts as no link.
    pub(crate) lists: Vec<PackingList>,
    /// The zone of the dates of the adventures and of the times on the screen.
    pub(crate) zone: TimeZone,
    pub(crate) layout: ScreenLayout,
}

impl App {
    /// Starts on the first adventure of the list and the outbound box.
    pub(crate) fn new(adventures: Vec<Adventure>, layout: Layout, zone: TimeZone) -> Self {
        let mut app = Self {
            adventures,
            trips: Vec::new(),
            places: Vec::new(),
            order: Vec::new(),
            pending: None,
            planned: 0,
            cursor: 0,
            scroll: 0,
            rows: 1,
            pane: Pane::Adventures,
            direction: Direction::Outbound,
            status: Status::default(),
            overlay: None,
            panes: Panes::new(layout, true),
            searching: None,
            ready: None,
            lists: Vec::new(),
            zone,
            layout: ScreenLayout::default(),
        };
        app.refresh_order();
        app
    }

    /// Takes the adventures of the Routes tab and keeps the cursor on the same adventure.
    pub(crate) fn set_adventures(&mut self, adventures: Vec<Adventure>) {
        let selected = self.selected().map(|adventure| adventure.id);
        self.adventures = adventures;
        self.sync_list(selected);
    }

    /// Takes the stored trips. An adventure without trips leaves the list, and the cursor stays
    /// on its adventure.
    pub(crate) fn set_trips(&mut self, trips: Vec<Trip>) {
        let selected = self.selected().map(|adventure| adventure.id);
        self.trips = trips;
        self.sync_list(selected);
    }

    /// Puts the cursor on the adventure `id`, if the list shows it.
    pub(crate) fn select_adventure(&mut self, id: AdventureId) {
        if let Some(index) = self
            .order
            .iter()
            .position(|&adventure| self.adventures[adventure].id == id)
        {
            self.cursor = index;
        }
    }

    /// `gt` of the Routes tab: the cursor goes to the adventure `id`, and the list takes the
    /// focus. A prompt of `f` belongs to the selected adventure and holds no id, so it closes
    /// for another adventure. The picker and the question hold their adventure, so they stay,
    /// and the cursor stays on their adventure: Enter or `y` works on the adventure that the
    /// list shows. An adventure without transport starts the flow of `a`.
    pub(crate) fn open_adventure(&mut self, id: AdventureId) {
        if !self.adventures.iter().any(|adventure| adventure.id == id) {
            self.status.error = Some("The adventure is gone.".to_owned());
            return;
        }
        if let Some(held) = self.held_adventure()
            && held != id
        {
            self.select_adventure(held);
            self.keep_cursor_visible();
            "Esc closes the open dialog, then gt opens the other adventure."
                .clone_into(&mut self.status.text);
            return;
        }
        if self.held_adventure().is_none() && !self.has_transport(id) {
            self.overlay = None;
            self.panes.show_list();
            self.start_transport(id);
            return;
        }
        let other = self.selected().is_none_or(|adventure| adventure.id != id);
        if other && matches!(self.overlay, Some(Overlay::Prompt(_))) {
            self.overlay = None;
        }
        self.select_adventure(id);
        self.keep_cursor_visible();
        self.pane = Pane::Adventures;
        self.panes.show_list();
    }

    /// The adventure of the open picker or question.
    const fn held_adventure(&self) -> Option<AdventureId> {
        match &self.overlay {
            Some(Overlay::Picker(picker)) => Some(picker.search.adventure),
            Some(Overlay::Question(question)) => Some(question.adventure),
            _ => None,
        }
    }

    /// Puts the adventures that the list shows into the two groups of the Routes tab.
    pub(crate) fn refresh_order(&mut self) {
        let shown: Vec<usize> = (0..self.adventures.len())
            .filter(|&index| self.shows(self.adventures[index].id))
            .collect();
        let (planned, done) = self.grouped(shown);
        self.planned = planned.len();
        self.order = planned.into_iter().chain(done).collect();
        self.cursor = self.cursor.min(self.order.len().saturating_sub(1));
    }

    /// Sorts the `indices` into `adventures` into the two groups of the Routes tab: the planned
    /// ones by the start date, the earliest first and the ones without a date last, the done
    /// ones by the start date, the latest first.
    pub(crate) fn grouped(&self, indices: Vec<usize>) -> (Vec<usize>, Vec<usize>) {
        let (mut planned, mut done): (Vec<usize>, Vec<usize>) = indices
            .into_iter()
            .partition(|&index| self.adventures[index].status == AdventureStatus::Planned);
        let start = |index: &usize| self.adventures[*index].start_date;
        planned.sort_by_key(|index| (start(index).is_none(), start(index)));
        done.sort_by_key(|index| Reverse(start(index)));
        (planned, done)
    }

    /// `true` for an adventure with a stored trip: its transport.
    pub(crate) fn has_transport(&self, id: AdventureId) -> bool {
        self.trips.iter().any(|trip| trip.adventure == id)
    }

    /// The selected adventure. `None` without adventures.
    pub(crate) fn selected(&self) -> Option<&Adventure> {
        self.adventure_at(self.cursor)
    }

    /// The adventure of the entry `index` of `order`.
    pub(crate) fn adventure_at(&self, index: usize) -> Option<&Adventure> {
        self.order
            .get(index)
            .and_then(|&adventure| self.adventures.get(adventure))
    }

    /// The number of adventures in the group of `status`.
    pub(crate) const fn group_count(&self, status: AdventureStatus) -> usize {
        match status {
            AdventureStatus::Planned => self.planned,
            AdventureStatus::Done => self.order.len() - self.planned,
        }
    }

    /// The stored trip of one direction of the adventure `id`.
    pub(crate) fn trip(&self, id: AdventureId, direction: Direction) -> Option<&Trip> {
        self.trips
            .iter()
            .find(|trip| trip.adventure == id && trip.direction == direction)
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

    /// The mode of the status bar follows the overlay.
    pub(crate) const fn mode(&self) -> Mode {
        match self.overlay {
            None => Mode::Normal,
            Some(Overlay::Help | Overlay::Commands) => Mode::Help,
            Some(Overlay::Command(_)) => Mode::Command,
            Some(Overlay::Prompt(_)) => Mode::Edit,
            Some(Overlay::Question(_)) => Mode::Confirm,
            Some(Overlay::Picker(_) | Overlay::Adventures(_)) => Mode::Pick,
        }
    }

    /// `true` while a prompt, a question, the picker or the help takes the keys, so `H` and `L`
    /// stay in the tab.
    pub(crate) const fn takes_letters(&self) -> bool {
        self.overlay.is_some()
    }

    /// The start point of the track for the outbound trip, the end point for the return trip:
    /// the planned track first, else the tracked track.
    pub(crate) fn track_point(
        adventure: &Adventure,
        direction: Direction,
    ) -> Option<crate::model::Coordinate> {
        let track = adventure
            .track(TrackKind::Planned)
            .or_else(|| adventure.track(TrackKind::Tracked))?;
        Some(match direction {
            Direction::Outbound => track.stats.start,
            Direction::Return => track.stats.end,
        })
    }
}
