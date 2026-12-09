//! The state of the Routes tab. Nothing here touches the terminal, the network or the disk, so
//! the tests drive it with plain values. A background task loads the shapes of the tracks, and
//! the session hands them in.

mod areas;
mod details;
mod dialog;
mod editor;
mod edits;
mod fetches;
mod filter;
mod forecast;
mod import;
mod links;
mod lists;
mod map;
mod marker;
mod merge;
mod navigation;
mod places;
mod pois;
mod shapes;
mod status;
#[cfg(test)]
pub(crate) mod tests;
mod zoom;

use std::{
    collections::{HashMap, HashSet, VecDeque},
    ops::ControlFlow,
    path::PathBuf,
};

use crossterm::event::KeyEvent;
use jiff::{Timestamp, civil::Date, tz::TimeZone};
use tuilibr::text_field::TextField;

use crate::{
    config::RoutesConfig,
    model::{Adventure, AdventureId, KeepPlanned, ListId, MapLayer, TrackKind, Transport},
    tracks::shape::Shapes,
    tui::{
        frame::{Layout, Panes},
        links::PackingList,
        routes::{
            keys::{Action, KeyMap},
            mouse::MouseState,
        },
    },
};

pub(crate) use details::{DetailBox, GRID};
pub(crate) use dialog::{Edit, Prompt, Question};
pub(crate) use fetches::{Fetches, PAUSE as FETCH_PAUSE, TrackKey};
pub(crate) use forecast::{ForecastState, Forecasts};
pub(crate) use links::{LIST_PICKER_TITLE, ListPicker};
pub(crate) use lists::Line;
pub(crate) use map::MapState;
#[cfg(test)]
pub(crate) use map::OVERLAY_PAUSE;
pub(crate) use merge::{MergeAsk, merge_answer_count, merge_answers, merge_question};
pub(crate) use places::{PLACE_PICKER_TITLE, PlacePicker};
pub(crate) use pois::PoiFocus;
#[cfg(test)]
pub(crate) use shapes::SHAPE_CACHE;
pub(crate) use status::{Mode, Overlay, Status};
pub(crate) use zoom::{Drawn, MapView};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pane {
    Adventures,
    Details,
}

/// Work that the app state cannot do itself. The session runs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Command {
    Quit,
    /// Reads the overlap of the lines of `from` and `into` for the question of a merge.
    MergeOverlap {
        from: AdventureId,
        into: AdventureId,
    },
    /// Merges `from` into `into`. `keep` picks the planned track if both have one.
    Merge {
        from: AdventureId,
        into: AdventureId,
        keep: KeepPlanned,
    },
    /// `zm`: stores `layer` as the tile layer of `id`.
    SetLayer {
        id: AdventureId,
        layer: MapLayer,
    },
    /// The Packing list box: links a copy of the template `list` to `id`, or removes the link with
    /// `None`.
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
    /// `:import`: imports the GPX file as the track of the kind into the adventure.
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

#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag is a separate setting of the tab, not a state of one machine"
)]
pub(crate) struct App {
    /// The key map with the first key of a pair, for the hint in the status bar.
    pub(crate) keys: KeyMap,
    /// The adventures in the order of their ids, as the store gives them.
    pub(crate) adventures: Vec<Adventure>,
    /// The shapes of the tracks of the last `SHAPE_CACHE` adventures that the user selected.
    pub(crate) shapes: HashMap<AdventureId, Shapes>,
    /// The adventures of `shapes`, the oldest first.
    shape_order: VecDeque<AdventureId>,
    /// The adventures whose shapes a background task loads now.
    pub(crate) loading: HashSet<AdventureId>,
    /// `true` while the task of a merge runs, so a second `:merge` waits for it.
    pub(crate) merging: bool,
    /// The adventures in `loading` whose task started before a merge. The result is old, so
    /// the session drops it.
    pub(crate) stale: HashSet<AdventureId>,
    pub(crate) pane: Pane,
    /// The adventure of `map_view`. `follow_selection` resets the map when the selection
    /// changes.
    pub(crate) followed: Option<AdventureId>,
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
    /// The first row of the column of the details on the screen: the boxes scroll together.
    pub(crate) detail_scroll: usize,
    /// The rows of the details that the last draw had room for, and the rows of the column.
    pub(crate) detail_rows: usize,
    pub(crate) detail_lines: usize,
    /// The box of the details with the focus.
    pub(crate) detail_box: DetailBox,
    /// `true` inside the focused box, after `i`. Esc leaves the box.
    pub(crate) in_box: bool,
    /// The inner cursors: an index into the POIs of the focused box (`listed_pois`) and into the
    /// links of the adventure.
    pub(crate) poi_cursor: usize,
    pub(crate) link_cursor: usize,
    /// The metre of the marker of the profile along the track on top (`App::marker`).
    pub(crate) profile_marker: u32,
    /// `true` when the last draw put the boxes in a grid of two columns, for the moves of the
    /// focus. Else the boxes stand in one column.
    pub(crate) detail_grid: bool,
    /// `true` after a move of the focus, so the next draw scrolls to show the focused box.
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
    /// `za`: the areas show on the map. On at the start.
    pub(crate) area_overlay: bool,
    /// `zl`: the legend of the map colours shows in the bottom border of the Map box. Off at the
    /// start.
    pub(crate) legend: bool,
    /// `zt`: the marked routes of Waymarked Trails show on the tile map. Off at the start.
    pub(crate) trails: bool,
    /// The fetches of the POIs.
    pub(crate) pois: Fetches,
    /// The daily forecasts at the start of the tracks, one per adventure.
    pub(crate) forecasts: Forecasts,
    /// `Enter` on a POI: the map shows the POI in its centre. Esc and another adventure end it.
    pub(crate) poi_focus: Option<PoiFocus>,
    /// The zoom and the pan of the tile map. Another adventure resets them.
    pub(crate) map_view: MapView,
    /// The packing lists of the Gear tab with their base weights. The loop hands them in.
    pub(crate) lists: Vec<PackingList>,
    /// The profile of brouter-web for `ob`, from the config.
    pub(crate) brouter_profile: String,
    /// The name of the file that `:import` imports now. A second import waits until it ends.
    pub(crate) importing: Option<String>,
    /// The home directory for a path with `~` in the prompt of `:import`.
    pub(crate) home: Option<PathBuf>,
    /// `true` when a file picker is available. Else `:import` opens the prompt of the path.
    pub(crate) file_picker: bool,
    /// The pick that `:import` asks the loop for. The loop lends the terminal to the picker.
    pub(crate) file_pick: Option<import::FilePick>,
    /// The folder of the last import of this session, where the picker starts.
    pub(crate) import_dir: Option<PathBuf>,
    /// The place name that the search of `ob` looks for now. Only its answer counts.
    pub(crate) place_search: Option<String>,
    /// The stored transports of the Transport tab. The loop hands them in at each tab change.
    pub(crate) transports: Vec<Transport>,
    /// The zone of the dates of `d`.
    pub(crate) zone: TimeZone,
    /// The dates of the offline data for the sources page. The session reads them at the start.
    pub(crate) offline_dates: crate::offline::Dates,
}

impl App {
    /// `true` when the offline file opened at the start, so the map draws its protected areas
    /// and needs no WMS of the BfN.
    pub(crate) const fn offline_areas(&self) -> bool {
        self.offline_dates.osm.is_some() || self.offline_dates.bfn.is_some()
    }

    /// The day of the clock in the zone of the app, for the spoken dates of `d`.
    pub(crate) fn today(&self) -> Date {
        Timestamp::now().to_zoned_datetime(self.zone.clone()).date()
    }

    /// Starts on the first adventure of the list.
    pub(crate) fn new(adventures: Vec<Adventure>, layout: Layout) -> Self {
        let mut app = Self {
            keys: KeyMap::default(),
            adventures,
            shapes: HashMap::new(),
            shape_order: VecDeque::new(),
            loading: HashSet::new(),
            merging: false,
            stale: HashSet::new(),
            pane: Pane::Adventures,
            followed: None,
            order: Vec::new(),
            planned: 0,
            cursor: 0,
            scroll: 0,
            rows: 1,
            detail_scroll: 0,
            detail_rows: 1,
            detail_lines: 0,
            detail_box: DetailBox::Map,
            in_box: false,
            poi_cursor: 0,
            profile_marker: 0,
            link_cursor: 0,
            detail_grid: true,
            detail_follow: false,
            status: Status::default(),
            overlay: None,
            filter: TextField::default(),
            mouse: MouseState::default(),
            panes: Panes::new(layout, true),
            map: MapState::default(),
            areas: Fetches::default(),
            area_overlay: true,
            legend: false,
            trails: false,
            pois: Fetches::default(),
            forecasts: Forecasts::default(),
            poi_focus: None,
            map_view: MapView::default(),
            lists: Vec::new(),
            brouter_profile: RoutesConfig::default().brouter_profile,
            importing: None,
            home: None,
            file_picker: false,
            file_pick: None,
            import_dir: None,
            place_search: None,
            offline_dates: crate::offline::Dates::default(),
            transports: Vec::new(),
            zone: TimeZone::system(),
        };
        app.refresh_order();
        app
    }

    /// A key of the open picker.
    pub(crate) fn picker_key(&mut self, key: &KeyEvent) -> Option<Command> {
        if self.place_picker().is_some() {
            return self.place_picker_key(key);
        }
        self.list_picker_key(key)
    }

    /// The transport of `adventure`, for `gt` and its hint.
    pub(crate) fn transport(&self, adventure: AdventureId) -> Option<&Transport> {
        self.transports
            .iter()
            .find(|transport| transport.adventure == Some(adventure))
    }

    /// The focus goes to the list, and a hidden list shows again.
    pub(crate) const fn focus_adventures(&mut self) {
        self.pane = Pane::Adventures;
        self.in_box = false;
        self.panes.show_list();
    }

    /// Gives the action its meaning in the current pane.
    pub(crate) fn apply(&mut self, action: Action) -> Option<Command> {
        if let Some(Overlay::Merge(from)) = self.overlay {
            return self.pick_key(from, action);
        }
        if let ControlFlow::Break(command) = self.box_key(action) {
            return command;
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
            Action::Quit => return Some(Command::Quit),
            Action::Back if self.poi_focus.is_some() => self.close_popup(),
            Action::NextLayer => return self.next_layer(),
            Action::ToggleAreas => self.toggle_areas(),
            Action::ToggleLegend => self.toggle_legend(),
            Action::ToggleTrails => self.toggle_trails(),
            Action::OpenMaps => return self.open_maps_key(),
            Action::OpenOsm => return self.open_osm_key(),
            Action::OpenWebsite => return self.open_website_key(),
            Action::Merge => {
                self.focus_adventures();
                self.start_merge();
            }
            Action::OpenList => return self.open_list(),
            Action::OpenWeather => return self.open_weather(),
            Action::OpenTransport => return self.open_transport(),
            Action::Add
            | Action::Rename
            | Action::Dates
            | Action::Edit
            | Action::ToggleStatus
            | Action::NextActivity
            | Action::ToggleGroup
            | Action::Remove
            | Action::Split
            | Action::MoveDown
            | Action::MoveUp
            | Action::OpenOutdooractive
            | Action::ChangeOutdooractive
            | Action::OpenBrouter => return self.edit_key(action),
            Action::Import => self.import_key(),
            // `i` in the list does nothing: the import is the command `:import`.
            Action::EnterBox => {}
            _ => match self.pane {
                Pane::Adventures => self.apply_adventures(action),
                Pane::Details => self.apply_details(action),
            },
        }
        None
    }
}
