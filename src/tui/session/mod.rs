//! The session: the four tabs, the shared picture cache and the loop over the events of the
//! terminal and the messages of the background tasks. The key `H`, the key `L` and a click on a
//! tab change the tab. `:` opens the command line of the current tab (command.rs). Every other
//! event goes to the session of the current tab. The keys `gp`, `gr` and `gw` of a tab ask the
//! loop for another tab (`links::Navigate`).

pub(crate) mod command;
mod editor;
mod event_loop;
pub(crate) mod gear;
pub(crate) mod routes;
mod task;
#[cfg(test)]
mod tests;
pub(crate) mod transport;
pub(crate) mod weather;

pub(crate) use event_loop::Lend;

use std::{io, ops::ControlFlow};

use crossterm::event::{
    Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEventKind,
};
use tokio::sync::mpsc;
use tuilibr::terminal::{
    answers::{Filtered, LateAnswerFilter},
    start::Start,
};

use crate::{
    config::Config,
    msg::Msg,
    paths::Paths,
    store::Store,
    tui::{
        Data,
        links::{self, Navigate},
        pictures::PictureCache,
        tabs::{Tab, TabBar},
    },
};

/// The tabs plus what the loop needs.
pub(crate) struct Session {
    /// The tab on the screen and the areas of the tabs on the bar of the last draw.
    bar: TabBar,
    gear: gear::Session,
    routes: routes::Session,
    transport: transport::Session,
    weather: weather::Session,
    pictures: PictureCache,
    answer_keys: LateAnswerFilter,
}

impl Session {
    /// The tabs start with the library, the places and the adventures of the store, the layout of
    /// the config and the answers of the terminal. glisr starts on the Weather tab.
    pub(crate) fn new(
        config: &Config,
        paths: Paths,
        store: Store,
        data: Data,
        terminal: Start,
        tx: mpsc::UnboundedSender<Msg>,
    ) -> Self {
        let (library, places, adventures) = data;
        let picker = routes::FilePicker::from_config(
            &config.routes.file_picker,
            std::env::var_os("PATH").as_deref(),
            paths.chooser_file(),
        );
        let offline = crate::offline::Source::new(&paths);
        let mut session = Self {
            bar: TabBar::new(Tab::Weather),
            gear: gear::Session::new(config, library, store.clone(), paths.sheets_dir()),
            transport: transport::Session::new(
                config,
                store.clone(),
                adventures.clone(),
                tx.clone(),
                paths.sheets_dir(),
            ),
            routes: routes::Session::new(
                config,
                store.clone(),
                adventures,
                tx.clone(),
                (paths.tiles_dir(), paths.sheets_dir()),
            ),
            weather: weather::Session::new(config, paths, store, places, tx),
            pictures: PictureCache::new(terminal, config.pictures),
            answer_keys: LateAnswerFilter::new(terminal.owed),
        };
        session.routes.use_file_picker(picker);
        session.routes.use_offline(Some(offline.clone()));
        session.weather.offline = Some(offline);
        session.share_links();
        session
    }

    /// Hands each tab the view of the other tab: the Routes tab gets the packing lists with
    /// their base weights, the Gear tab gets the adventures with a list, and the Transport tab
    /// gets the adventures and the places. The Routes tab also gets the transports that the
    /// Transport tab loads from the store. Only the tab on the screen edits, so a change of the
    /// tab is the moment to share. The adventures load again first: a list removal in the Gear
    /// tab clears their packing list in the store, and SQLite gives the id to the next list. The
    /// Transport tab forgets each removed adventure before, because SQLite can give its id to a
    /// new adventure.
    fn share_links(&mut self) {
        for id in self.routes.removed.drain(..) {
            self.transport.app.forget_adventure(id);
        }
        self.routes.reload_adventures();
        if std::mem::take(&mut self.routes.gear_stale) {
            self.gear.load_library();
        }
        self.routes.app.lists = links::packing_lists(&self.gear.app.library);
        self.gear.app.adventures = links::linked_adventures(&self.routes.app.adventures);
        self.transport.share(
            &self.routes.app.adventures,
            &self.weather.app.places,
            &self.routes.app.lists,
        );
        self.routes
            .app
            .transports
            .clone_from(&self.transport.app.transports);
    }

    /// Changes the tab. The tab that goes away drops its pending first key of a pair, and the
    /// Transport tab drops the adventure of a flow without transport.
    fn change_tab(&mut self, tab: Tab) {
        if self.bar.current == Tab::Transport && tab != Tab::Transport {
            self.transport.leave();
        }
        self.weather.left_tab();
        self.routes.left_tab();
        self.transport.left_tab();
        self.gear.left_tab();
        self.bar.current = tab;
        self.share_links();
        // The reload can drop the shapes or add dates, and no Routes key has run yet.
        if tab == Tab::Routes {
            self.routes.follow_selection();
        }
    }

    /// Carries the request of a tab to the other tab, and changes to it.
    fn navigate(&mut self, request: Navigate) {
        match request {
            Navigate::Gear(list) => {
                self.change_tab(Tab::Gear);
                self.gear.app.open_list(list);
            }
            Navigate::Routes(id) => {
                self.change_tab(Tab::Routes);
                self.routes.open_adventure(id);
            }
            Navigate::Weather { place, day } => {
                self.change_tab(Tab::Weather);
                self.weather.open_place(&place, day);
            }
            Navigate::Transport(id) => {
                self.change_tab(Tab::Transport);
                self.transport.open_adventure(id);
            }
        }
    }

    /// Deletes the pictures before the terminal returns to its old state.
    pub(super) fn delete_pictures(&mut self, out: &mut impl io::Write) -> io::Result<()> {
        self.pictures.delete_all(out)
    }

    /// A burst of messages costs one draw, not one each.
    fn drain_messages(&mut self, first: Msg, messages: &mut mpsc::UnboundedReceiver<Msg>) -> bool {
        let mut changed = self.on_message(first);
        while let Ok(message) = messages.try_recv() {
            changed |= self.on_message(message);
        }
        changed
    }

    /// The Routes tab takes the shapes, the imports, the areas, the POIs, the forecasts, the
    /// places and the maps of its tasks, and the Transport tab its searches and its places. The
    /// Weather tab takes the other messages.
    fn on_message(&mut self, message: Msg) -> bool {
        match message {
            Msg::ShapesLoaded { .. }
            | Msg::ImportLoaded(_)
            | Msg::ImportDrafted(_)
            | Msg::AreasFetched { .. }
            | Msg::PoisFetched { .. }
            | Msg::RouteForecastFetched { .. }
            | Msg::SheetWritten(_)
            | Msg::MergeOverlapRead { .. }
            | Msg::Merged { .. }
            | Msg::PlacesFound { .. } => self.routes.on_message(message),
            Msg::MapRendered { spec, result } => {
                self.routes.map_rendered(spec, result, &mut self.pictures)
            }
            Msg::TripsFound { .. } | Msg::TransportPlacesFound { .. } => {
                self.transport.on_message(message)
            }
            _ => self.weather.on_message(message),
        }
    }

    /// Takes terminal answers before the events of the same read. A resize and a focus gain
    /// invalidate the terminal screen. A lost picture needs a draw so its pixels go out again.
    fn on_filtered(&mut self, read: Filtered) -> ControlFlow<(), bool> {
        for answer in &read.answers {
            self.pictures.answer(answer);
        }
        let mut changed = self.pictures.has_lost();
        for event in read.events {
            match event {
                Event::Resize(columns, rows) => self.pictures.resized(columns, rows),
                Event::FocusGained => self.pictures.focus_gained(),
                _ => {}
            }
            if self.on_event(&event) {
                return ControlFlow::Break(());
            }
            changed |= changes_screen(&event, self.bar.current == Tab::Routes);
        }
        ControlFlow::Continue(changed)
    }

    /// Hands the event to the command line, changes the tab, or hands the event to the session of
    /// the current tab. A request of that tab for another tab changes to it. When the user quits,
    /// the result is `true`.
    fn on_event(&mut self, event: &Event) -> bool {
        // `Ctrl-c` quits in every tab and every mode, in a text input and on the command line too.
        if let Event::Key(key) = event
            && key.kind != KeyEventKind::Release
            && key.code == KeyCode::Char('c')
            && key.modifiers.contains(KeyModifiers::CONTROL)
        {
            return true;
        }
        if let Some(quit) = self.command_event(event) {
            return quit;
        }
        if let Some(tab) = self.tab_for(event) {
            self.change_tab(tab);
            return false;
        }
        let (quit, request) = match self.bar.current {
            Tab::Weather => (self.weather.on_event(event), None),
            Tab::Gear => (self.gear.on_event(event), self.gear.take_navigation()),
            Tab::Routes => (self.routes.on_event(event), self.routes.take_navigation()),
            Tab::Transport => (
                self.transport.on_event(event),
                self.transport.take_navigation(),
            ),
        };
        if let Some(request) = request {
            self.navigate(request);
        }
        quit
    }

    /// The tab that `event` asks for: `H` and `L` step through the tabs, and a click selects
    /// the tab under it. A text input, a dialog or the help keeps the keys and the clicks.
    fn tab_for(&self, event: &Event) -> Option<Tab> {
        let takes_letters = match self.bar.current {
            Tab::Weather => self.weather.takes_letters(),
            Tab::Gear => self.gear.takes_letters(),
            Tab::Routes => self.routes.takes_letters(),
            Tab::Transport => self.transport.takes_letters(),
        };
        if takes_letters {
            return None;
        }
        match event {
            Event::Key(key) if key.kind != KeyEventKind::Release && is_plain(key) => {
                match key.code {
                    KeyCode::Char('H') => Some(self.bar.current.previous()),
                    KeyCode::Char('L') => Some(self.bar.current.next()),
                    _ => None,
                }
            }
            Event::Mouse(mouse) if mouse.kind == MouseEventKind::Down(MouseButton::Left) => {
                self.bar.tab_at(mouse.column, mouse.row)
            }
            _ => None,
        }
    }
}

/// `true` for a key without Ctrl and Alt. Shift is part of an upper-case letter.
fn is_plain(key: &KeyEvent) -> bool {
    !key.modifiers
        .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT)
}

/// The mouse events that the apps act on.
pub(super) const fn mouse_acts(kind: MouseEventKind) -> bool {
    matches!(
        kind,
        MouseEventKind::Down(_) | MouseEventKind::ScrollUp | MouseEventKind::ScrollDown
    )
}

/// The left drag and its release, for the pan of the map of the Routes tab. The other tabs do
/// not get them, so a release does not clear the status of their click.
pub(super) const fn mouse_drags(kind: MouseEventKind) -> bool {
    matches!(
        kind,
        MouseEventKind::Drag(MouseButton::Left) | MouseEventKind::Up(MouseButton::Left)
    )
}

/// `false` for the events that `on_event` ignores. Mouse capture reports every pointer move,
/// and a draw for each move costs time but changes nothing. Only the Routes tab (`routes`)
/// acts on a left drag and its release.
fn changes_screen(event: &Event, routes: bool) -> bool {
    match event {
        Event::Key(key) => key.kind != KeyEventKind::Release,
        Event::Mouse(mouse) => mouse_acts(mouse.kind) || routes && mouse_drags(mouse.kind),
        Event::Resize(..) | Event::FocusGained => true,
        _ => false,
    }
}
