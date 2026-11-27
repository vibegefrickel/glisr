//! The state of the Routes tab. Nothing here touches the terminal, the network or the disk, so
//! the tests drive it with plain values. A background task loads the shapes of the tracks, and
//! the session hands them in.

mod areas;
mod details;
mod dialog;
mod editor;
mod edits;
mod fetches;
mod import;
mod links;
mod lists;
mod map;
mod merge;
mod navigation;
mod places;
mod pois;
#[cfg(test)]
pub(crate) mod tests;

use std::{
    collections::{HashMap, HashSet, VecDeque},
    path::PathBuf,
};

use crossterm::event::{KeyCode, KeyEvent};
use jiff::tz::TimeZone;
use tuilibr::text_field::{TextField, line_edit_for_key};

use crate::{
    config::RoutesConfig,
    model::{Adventure, AdventureId, Direction, KeepPlanned, ListId, MapLayer, TrackKind, Trip},
    tracks::shape::Shapes,
    tui::{
        frame::{Layout, Panes},
        links::PackingList,
        routes::{keys::Action, mouse::MouseState},
    },
};

pub(crate) use details::Stop;
pub(crate) use dialog::{Edit, Prompt, Question};
pub(crate) use fetches::{Fetches, PAUSE as FETCH_PAUSE, TrackKey};
pub(crate) use links::{LIST_PICKER_TITLE, ListPicker};
pub(crate) use lists::Line;
pub(crate) use map::MapState;
#[cfg(test)]
pub(crate) use map::OVERLAY_PAUSE;
pub(crate) use merge::{MergeAsk, merge_answer_count, merge_answers, merge_question};
pub(crate) use places::{PLACE_PICKER_TITLE, PlacePicker};
pub(crate) use pois::PoiFocus;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pane {
    Adventures,
    Details,
}

/// The track that the map draws on top, and that the profile shows. `Tab` cycles the views.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum View {
    /// Both tracks in their colours. The tracked track is on top, if there is one.
    Both,
    Planned,
    Tracked,
}

impl View {
    /// The word on the legend row.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Both => "both",
            Self::Planned => "planned",
            Self::Tracked => "tracked",
        }
    }

    /// `Tab`: both, planned, tracked, then both again.
    const fn next(self) -> Self {
        match self {
            Self::Both => Self::Planned,
            Self::Planned => Self::Tracked,
            Self::Tracked => Self::Both,
        }
    }
}

/// Work that the app state cannot do itself. The session runs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Command {
    Quit,
    /// Merges `from` into `into`. `keep` picks the planned track if both have one.
    Merge {
        from: AdventureId,
        into: AdventureId,
        keep: KeepPlanned,
    },
    /// `gm`: stores `layer` as the tile layer of `id`.
    SetLayer {
        id: AdventureId,
        layer: MapLayer,
    },
    /// `p`: stores `list` as the packing list of `id`, or removes the link with `None`.
    SetList {
        id: AdventureId,
        list: Option<ListId>,
    },
    /// `gp`: the loop opens the list in the Gear tab.
    OpenList(ListId),
    /// `gw`: the loop opens the start point of the adventure in the Weather tab.
    OpenWeather(AdventureId),
    /// `gt`: the loop opens the adventure in the Transport tab.
    OpenTransport(AdventureId),
    /// A write of the store, then the load of the adventures.
    Edit(Edit),
    /// Opens a web URL in the browser: a link, Outdooractive or brouter-web.
    Open(String),
    /// `ob` without a track: searches the place name for brouter-web.
    SearchPlace(String),
    /// `i`: imports the GPX file as the track of the kind into the adventure.
    Import {
        id: AdventureId,
        kind: TrackKind,
        file: PathBuf,
    },
    /// The answer to a question of the import: `true` for `y`.
    ImportAnswer(bool),
    /// `r`: fetches the protected areas and the POIs along the track of the kind again.
    Fetch {
        id: AdventureId,
        kind: TrackKind,
    },
}

/// What takes the keys before the panes.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Overlay {
    /// The user types the `/` filter, so the letters go into it.
    Filter,
    /// The help screen.
    Help,
    /// `M`: the user picks the adventure that takes the selected one (`from`).
    Merge(AdventureId),
    /// The question of the merge waits for `y`, `o` or Esc.
    MergeAsk(MergeAsk),
    /// `p`: the picker of the packing list over the details.
    ListPicker(ListPicker),
    /// `ob`: the picker of the hits of the place search over the details.
    PlacePicker(PlacePicker),
    /// A prompt or the draft of the notes in the message row.
    Prompt(Prompt),
    /// A question before a removal waits for `y` or Esc.
    Question(Question),
}

/// The mode of the status bar, as in vim.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    Normal,
    Filter,
    Merge,
    Pick,
    Help,
    /// The user types into a prompt or the draft of the notes.
    Edit,
    /// A question waits for `y` or Esc.
    Confirm,
}

impl Mode {
    /// The name in the long block.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Normal => "NORMAL",
            Self::Filter => "FILTER",
            Self::Merge => "MERGE",
            Self::Pick => "PICK",
            Self::Help => "HELP",
            Self::Edit => "EDIT",
            Self::Confirm => "CONFIRM",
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
    /// The next key or click clears the text and the error.
    pub(crate) fn clear(&mut self) {
        self.text.clear();
        self.error = None;
    }
}

/// The adventures whose shapes stay in memory. The cache drops the oldest one after that.
pub(crate) const SHAPE_CACHE: usize = 8;

pub(crate) struct App {
    /// The adventures in the order of their ids, as the store gives them.
    pub(crate) adventures: Vec<Adventure>,
    /// The shapes of the tracks of the last `SHAPE_CACHE` adventures that the user selected.
    pub(crate) shapes: HashMap<AdventureId, Shapes>,
    /// The adventures of `shapes`, the oldest first.
    shape_order: VecDeque<AdventureId>,
    /// The adventures whose shapes a background task loads now.
    pub(crate) loading: HashSet<AdventureId>,
    /// The adventures in `loading` whose task started before a merge. The result is old, so
    /// the session drops it.
    pub(crate) stale: HashSet<AdventureId>,
    pub(crate) pane: Pane,
    /// The view of `Tab`. It belongs to `view_adventure`, and another adventure starts with
    /// the view "both".
    pub(crate) view: View,
    /// The adventure of `view`. `follow_selection` resets the view when the selection changes.
    pub(crate) view_adventure: Option<AdventureId>,
    /// The indices into `adventures` in the order of the list: the planned group first, then
    /// the done group. The filter narrows it.
    pub(crate) order: Vec<usize>,
    /// The planned adventures at the start of `order`.
    pub(crate) planned: usize,
    /// The selected entry of `order`.
    pub(crate) cursor: usize,
    /// The first line of the list on the screen.
    pub(crate) scroll: usize,
    /// The lines of the list that the last draw had room for.
    pub(crate) rows: usize,
    /// The first row of the column of the details on the screen: the header, the map and the
    /// lines below the map scroll together.
    pub(crate) detail_scroll: usize,
    /// The scroll of the last draw, so a scroll into the map knows its direction.
    pub(crate) detail_previous: usize,
    /// The rows of the details that the last draw had room for, and the rows of the column.
    pub(crate) detail_rows: usize,
    pub(crate) detail_lines: usize,
    /// The stop of the cursor in the part below the map, an index into `stops`.
    pub(crate) detail_cursor: usize,
    /// `true` after a move of the cursor of the details, so the next draw scrolls to show it.
    pub(crate) detail_follow: bool,
    pub(crate) status: Status,
    pub(crate) overlay: Option<Overlay>,
    /// The `/` filter. The list shows only the adventures whose name or region contains it.
    pub(crate) filter: TextField,
    pub(crate) mouse: MouseState,
    /// The layout of this run: the config value at the start, then `B` and `Ctrl-B`.
    pub(crate) panes: Panes,
    /// The tile map of the details pane.
    pub(crate) map: MapState,
    /// The fetches of the protected areas.
    pub(crate) areas: Fetches,
    /// `ga`: the areas show on the map. On at the start.
    pub(crate) area_overlay: bool,
    /// The fetches of the POIs.
    pub(crate) pois: Fetches,
    /// `Enter` on a POI: the map shows the POI in its centre. Esc and another adventure end it.
    pub(crate) poi_focus: Option<PoiFocus>,
    /// The packing lists of the Gear tab with their base weights. The loop hands them in.
    pub(crate) lists: Vec<PackingList>,
    /// The profile of brouter-web for `ob`, from the config.
    pub(crate) brouter_profile: String,
    /// The name of the file that `i` imports now. A second `i` waits until the import ends.
    pub(crate) importing: Option<String>,
    /// The home directory for a path with `~` in the prompt of `i`.
    pub(crate) home: Option<PathBuf>,
    /// The place name that the search of `ob` looks for now. Only its answer counts.
    pub(crate) place_search: Option<String>,
    /// The stored trips of the Transport tab. The loop hands them in at each tab change.
    pub(crate) trips: Vec<Trip>,
    /// The zone of the departures of the trips in the header.
    pub(crate) zone: TimeZone,
}

impl App {
    /// Starts on the first adventure of the list.
    pub(crate) fn new(adventures: Vec<Adventure>, layout: Layout) -> Self {
        let mut app = Self {
            adventures,
            shapes: HashMap::new(),
            shape_order: VecDeque::new(),
            loading: HashSet::new(),
            stale: HashSet::new(),
            pane: Pane::Adventures,
            view: View::Both,
            view_adventure: None,
            order: Vec::new(),
            planned: 0,
            cursor: 0,
            scroll: 0,
            rows: 1,
            detail_scroll: 0,
            detail_previous: 0,
            detail_rows: 1,
            detail_lines: 0,
            detail_cursor: 0,
            detail_follow: false,
            status: Status::default(),
            overlay: None,
            filter: TextField::default(),
            mouse: MouseState::default(),
            panes: Panes::new(layout, true),
            map: MapState::default(),
            areas: Fetches::default(),
            area_overlay: true,
            pois: Fetches::default(),
            poi_focus: None,
            lists: Vec::new(),
            brouter_profile: RoutesConfig::default().brouter_profile,
            importing: None,
            home: None,
            place_search: None,
            trips: Vec::new(),
            zone: TimeZone::system(),
        };
        app.refresh_order();
        app
    }

    /// Keeps the shapes of an adventure and drops the oldest ones above `SHAPE_CACHE`.
    pub(crate) fn store_shapes(&mut self, id: AdventureId, shapes: Shapes) {
        self.loading.remove(&id);
        self.shape_order.retain(|known| *known != id);
        self.shape_order.push_back(id);
        self.shapes.insert(id, shapes);
        while self.shape_order.len() > SHAPE_CACHE {
            if let Some(oldest) = self.shape_order.pop_front() {
                self.shapes.remove(&oldest);
            }
        }
    }

    /// Drops the shapes of an adventure whose tracks changed. A task that still loads them has
    /// an old result, so the adventure becomes stale. The new tracks ask for their areas and
    /// their POIs.
    pub(crate) fn drop_shapes(&mut self, id: AdventureId) {
        self.shapes.remove(&id);
        self.shape_order.retain(|known| *known != id);
        self.areas.forget(id);
        self.pois.forget(id);
        if self.loading.contains(&id) {
            self.stale.insert(id);
        }
    }

    /// Marks the shapes of a selected adventure as the newest, so the cache drops the adventure
    /// that the user left longest ago.
    pub(crate) fn touch_shapes(&mut self, id: AdventureId) {
        if let Some(position) = self.shape_order.iter().position(|known| *known == id) {
            self.shape_order.remove(position);
            self.shape_order.push_back(id);
        }
    }

    /// The mode of the status bar follows the overlay.
    pub(crate) const fn mode(&self) -> Mode {
        match self.overlay {
            None => Mode::Normal,
            Some(Overlay::Filter) => Mode::Filter,
            Some(Overlay::Merge(_) | Overlay::MergeAsk(_)) => Mode::Merge,
            Some(Overlay::ListPicker(_) | Overlay::PlacePicker(_)) => Mode::Pick,
            Some(Overlay::Help) => Mode::Help,
            Some(Overlay::Prompt(_)) => Mode::Edit,
            Some(Overlay::Question(_)) => Mode::Confirm,
        }
    }

    /// `true` while the user types the filter, so the session sends the letters there.
    pub(crate) fn filtering(&self) -> bool {
        self.overlay == Some(Overlay::Filter)
    }

    /// `true` while a picker takes the keys: the packing lists of `p` or the places of `ob`.
    pub(crate) const fn picking(&self) -> bool {
        matches!(
            self.overlay,
            Some(Overlay::ListPicker(_) | Overlay::PlacePicker(_))
        )
    }

    /// A key of the open picker.
    pub(crate) fn picker_key(&mut self, key: &KeyEvent) -> Option<Command> {
        if self.place_picker().is_some() {
            return self.place_picker_key(key);
        }
        self.list_picker_key(key)
    }

    /// The stored trip of one direction of `adventure`.
    pub(crate) fn trip(&self, adventure: AdventureId, direction: Direction) -> Option<&Trip> {
        self.trips
            .iter()
            .find(|trip| trip.adventure == adventure && trip.direction == direction)
    }

    /// `true` while the help waits. Then a click counts as a key, and the wheel does nothing.
    pub(crate) fn waits_for_a_key(&self) -> bool {
        self.overlay == Some(Overlay::Help)
    }

    /// The track that the map draws on top and that the profile shows. The view "both" takes
    /// the tracked track, if there is one. A view without its track has none.
    pub(crate) fn top_track(&self, adventure: &Adventure) -> Option<TrackKind> {
        let kind = match self.view {
            View::Both if adventure.track(TrackKind::Tracked).is_some() => TrackKind::Tracked,
            View::Both | View::Planned => TrackKind::Planned,
            View::Tracked => TrackKind::Tracked,
        };
        adventure.track(kind).map(|_| kind)
    }

    /// `Tab`: the next view. The map shows the whole track again, and the cursor stays on its
    /// line, also when the other track has other POIs.
    fn next_view(&mut self) {
        let place = self.cursor_place();
        self.view = self.view.next();
        self.poi_focus = None;
        self.detail_scroll = 0;
        self.detail_follow = true;
        self.restore_cursor(place);
    }

    /// The focus goes to the list, and a hidden list shows again.
    pub(crate) const fn focus_adventures(&mut self) {
        self.pane = Pane::Adventures;
        self.panes.show_list();
    }

    /// Gives the action its meaning in the current pane.
    pub(crate) fn apply(&mut self, action: Action) -> Option<Command> {
        if let Some(Overlay::Merge(from)) = self.overlay {
            return self.pick_key(from, action);
        }
        match action {
            Action::Help => self.overlay = Some(Overlay::Help),
            Action::ToggleLayout => self.panes.toggle_layout(),
            Action::ToggleList => {
                self.panes.toggle_list();
                if !self.panes.list_shown() {
                    self.pane = Pane::Details;
                }
            }
            Action::Filter => {
                self.focus_adventures();
                self.overlay = Some(Overlay::Filter);
            }
            Action::NextView => self.next_view(),
            Action::Quit => return Some(Command::Quit),
            Action::Back if self.poi_focus.is_some() => self.end_poi_focus(),
            Action::NextLayer => return self.next_layer(),
            Action::ToggleAreas => self.toggle_areas(),
            Action::Fetch => return self.fetch_key(),
            Action::OpenMaps => return self.open_maps_key(),
            Action::PackingList => self.open_list_picker(),
            Action::OpenList => return self.open_list(),
            Action::OpenWeather => return self.open_weather(),
            Action::OpenTransport => return self.open_transport(),
            Action::Add
            | Action::Rename
            | Action::Dates
            | Action::Edit
            | Action::ToggleStatus
            | Action::Remove
            | Action::MoveDown
            | Action::MoveUp
            | Action::OpenOutdooractive
            | Action::ChangeOutdooractive
            | Action::OpenBrouter => return self.edit_key(action),
            Action::Import => self.import_key(),
            _ => match self.pane {
                Pane::Adventures => self.apply_adventures(action),
                Pane::Details => return self.apply_details(action),
            },
        }
        None
    }

    /// A key while the user types the filter. Enter keeps the filter, and Esc clears it. The
    /// other keys edit the text.
    pub(crate) fn filter_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Enter => self.overlay = None,
            KeyCode::Esc => {
                self.overlay = None;
                self.set_filter("");
            }
            _ => {
                if line_edit_for_key(&key).is_some_and(|edit| self.filter.edit_text(edit)) {
                    self.filter_changed();
                }
            }
        }
        if !self.filtering() && !self.filter.is_empty() {
            self.status.text = format!("filter: {} · Esc clears", self.filter.text());
        }
    }

    /// A new filter puts the cursor on the first adventure that matches.
    pub(crate) fn set_filter(&mut self, filter: &str) {
        self.filter = TextField::from(filter);
        self.filter_changed();
    }

    /// The text of the filter changed, so the order, the cursor and the scroll start again.
    pub(super) fn filter_changed(&mut self) {
        self.refresh_order();
        self.cursor = 0;
        self.scroll = 0;
        self.detail_scroll = 0;
        self.detail_cursor = 0;
    }
}
