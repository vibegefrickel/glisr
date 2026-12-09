//! The state of the TUI. Nothing here touches the terminal, the network or the disk, so the
//! tests drive it with plain values.

mod add;
mod filter;
mod lists;
mod navigation;
mod open;
mod places;
mod status;
#[cfg(test)]
pub(crate) mod tests;

use std::collections::HashMap;

use jiff::civil::Date;
use tuilibr::text_field::TextField;

use crate::{
    model::{Forecast, Place, PlaceId},
    tui::weather::{
        frame::{Layout, Panes},
        keys::{Action, KeyMap},
        mouse::MouseState,
    },
};

pub(crate) use crate::tui::prompt::remove_question;
pub(crate) use add::Search;
pub(crate) use status::{Mode, Overlay, Status};

/// The days of one band of the weather pane. A narrow pane shows fewer, a wide pane up to 5.
pub(crate) const BAND_DAYS: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pane {
    Places,
    Weather,
}

/// Work that the app state cannot do itself. The session runs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Command {
    Quit,
    /// `oo`: the URL for the browser.
    Browse(String),
    /// The places changed: save them in the store.
    Save,
    /// A place joined the list. The session writes the file and fetches the forecast. For a
    /// place by coordinates, it asks for the closest name.
    Added {
        id: PlaceId,
        lookup: bool,
    },
    /// A place left the list. The session deletes its cache file and saves the places.
    Removed(PlaceId),
    /// Enter in the add dialog: search the text.
    Search(String),
    /// `r`: fetch all places now.
    Refresh,
}

/// How the place pane lists its entries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PlaceList {
    /// The starred places stay on top with a line under them, and only the places below scroll.
    Split,
    /// The pane is short or has no starred places, so the whole list scrolls.
    Compact,
}

pub(crate) struct App {
    /// The key map with the first key of a pair, for the hint in the status bar.
    pub(crate) keys: KeyMap,
    /// The places in the order of the store.
    pub(crate) places: Vec<Place>,
    /// The last forecast of each place: from the cache at the start, then from the fetch.
    pub(crate) forecasts: HashMap<PlaceId, Forecast>,
    pub(crate) pane: Pane,
    /// The indices into `places` in display order: the starred places first, then the others. The
    /// filter narrows it.
    pub(crate) order: Vec<usize>,
    /// The starred places at the start of `order`.
    pub(crate) starred: usize,
    /// The selected entry of `order`.
    pub(crate) place_cursor: usize,
    /// The first place below the starred places on the screen. In a compact list, it is the first
    /// entry of the whole list, and the starred places count too.
    pub(crate) place_scroll: usize,
    pub(crate) place_list: PlaceList,
    /// The entries below the starred places that the last draw had room for.
    pub(crate) place_rows: usize,
    /// The first day on the screen, counted from today. The band on the screen is the band that
    /// holds it, so a new width keeps the day in view.
    pub(crate) first_day: usize,
    /// The days of each band at the last draw: `BAND_DAYS`, fewer in a narrow pane, up to 5 in a
    /// wide pane.
    pub(crate) band_days: usize,
    /// The days from today of the selected forecast at the last draw.
    pub(crate) days_total: usize,
    pub(crate) status: Status,
    /// `true` while the fetch of all places runs. The status bar shows it.
    pub(crate) fetching: bool,
    /// What takes the keys before the panes. `None` while the panes take them.
    pub(crate) overlay: Option<Overlay>,
    /// The `/` filter. The place list shows only the titles that contain it.
    pub(crate) filter: TextField,
    /// The text of the add dialog and of the rename dialog.
    pub(crate) input: TextField,
    /// The search of `a`, from Enter until the user picks a result or cancels.
    pub(crate) search: Option<Search>,
    pub(crate) mouse: MouseState,
    /// The layout of this run and the place list: the config value at the start, then `B` and
    /// `Ctrl-B`.
    pub(crate) panes: Panes,
    /// `gw`: the start day of a trip at a place. The weather pane scrolls to it when the
    /// forecast of the place arrives.
    pub(crate) wanted_day: Option<(PlaceId, Date)>,
}

impl App {
    /// Starts on the first place in the place pane, because the list shows every place at once.
    pub(crate) fn new(places: Vec<Place>, layout: Layout) -> Self {
        let mut app = Self {
            keys: KeyMap::default(),
            places,
            forecasts: HashMap::new(),
            pane: Pane::Places,
            order: Vec::new(),
            starred: 0,
            place_cursor: 0,
            place_scroll: 0,
            place_list: PlaceList::Split,
            place_rows: 1,
            first_day: 0,
            band_days: BAND_DAYS,
            days_total: 0,
            status: Status::default(),
            fetching: false,
            overlay: None,
            filter: TextField::default(),
            input: TextField::default(),
            search: None,
            mouse: MouseState::default(),
            panes: Panes::new(layout, true),
            wanted_day: None,
        };
        app.refresh_order();
        app
    }

    /// `B` switches between the two layouts. The config file keeps its own value.
    const fn toggle_layout(&mut self) {
        self.panes.toggle_layout();
    }

    /// `Ctrl-B` hides the place list and gives the focus to the weather, or shows the list.
    const fn toggle_list(&mut self) {
        self.panes.toggle_list();
        if !self.panes.list_shown() {
            self.pane = Pane::Weather;
        }
    }

    /// The focus goes to the place list, and a hidden list shows again.
    pub(crate) const fn focus_places(&mut self) {
        self.pane = Pane::Places;
        self.panes.show_list();
    }

    /// The URL for `oo`: the place on openstreetmap.org in the place pane, the forecast on
    /// open-meteo.com in the weather pane.
    fn browse_url(&self) -> Option<String> {
        let place = self.selected_place()?;
        let (latitude, longitude) = (place.latitude, place.longitude);
        Some(match self.pane {
            Pane::Places => format!(
                "https://www.openstreetmap.org/?mlat={latitude:.4}&mlon={longitude:.4}\
                 #map=12/{latitude:.4}/{longitude:.4}"
            ),
            Pane::Weather => format!(
                "https://open-meteo.com/en/docs?latitude={latitude:.4}&longitude={longitude:.4}\
                 &timezone=auto"
            ),
        })
    }

    /// Gives the action its meaning in the current pane.
    pub(crate) fn apply(&mut self, action: Action) -> Option<Command> {
        // The help screen takes the next key, whatever it is.
        if self.waits_for_a_key() {
            self.overlay = None;
            return None;
        }
        match action {
            Action::Help => {
                self.overlay = Some(Overlay::Help);
                None
            }
            Action::ToggleLayout => {
                self.toggle_layout();
                None
            }
            Action::ToggleList => {
                self.toggle_list();
                None
            }
            Action::Filter => {
                self.start_filter();
                None
            }
            Action::OpenInBrowser => self.browse_url().map(Command::Browse),
            Action::Quit => Some(Command::Quit),
            Action::Refresh => Some(Command::Refresh),
            Action::Add
            | Action::Rename
            | Action::Remove
            | Action::Yes
            | Action::Star
            | Action::MoveDown
            | Action::MoveUp => self.apply_place_edit(action),
            _ => match self.pane {
                Pane::Places => self.apply_places(action),
                Pane::Weather => self.apply_weather(action),
            },
        }
    }
}
