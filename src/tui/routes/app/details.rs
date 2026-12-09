//! The boxes of the details below the header and their focus. `h` `j` `k` `l` move the focus in
//! the grid of the boxes, `i` enters the focused box, and Esc leaves it. Inside the map,
//! `h` `j` `k` `l` pan. Inside the POIs and the links, `j` `k` move an inner cursor. The boxes
//! with a jump and the notes run their action directly.

use std::ops::ControlFlow;

use crate::{
    model::{Adventure, AdventureId, Link, LinkId, NoteKind, Poi, PoiGroup},
    pois::facts,
    tui::{
        routes::{
            app::{
                App, Command, Pane,
                dialog::{Edit, PromptKind, QuestionKind},
            },
            keys::Action,
        },
        web::prompt_text,
    },
};

/// A box of the details below the header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DetailBox {
    Map,
    Elevation,
    /// The POIs of one group along the track on top: one box per group, so no list gets long.
    Pois(PoiGroup),
    Transport,
    Areas,
    /// The stretches without water along the track on top.
    WaterGaps,
    Forecast,
    Links,
    PackingList,
    Notes,
    PostNotes,
}

/// The boxes in the grid of two columns. A full-width box fills both cells of its row. The draw
/// and the moves of the focus both read this table. The water comes first, as on the sheet.
pub(crate) const GRID: [[DetailBox; 2]; 8] = [
    [DetailBox::Map, DetailBox::Map],
    [DetailBox::Elevation, DetailBox::Elevation],
    [DetailBox::Pois(PoiGroup::Water), DetailBox::WaterGaps],
    [
        DetailBox::Pois(PoiGroup::Food),
        DetailBox::Pois(PoiGroup::StayAndGo),
    ],
    [DetailBox::Pois(PoiGroup::Sights), DetailBox::Areas],
    [DetailBox::Transport, DetailBox::Forecast],
    [DetailBox::PackingList, DetailBox::Links],
    [DetailBox::Notes, DetailBox::PostNotes],
];

impl DetailBox {
    /// The boxes in reading order: the order of the layout of one column.
    pub(crate) const ALL: [Self; 14] = [
        Self::Map,
        Self::Elevation,
        Self::Pois(PoiGroup::Water),
        Self::WaterGaps,
        Self::Pois(PoiGroup::Food),
        Self::Pois(PoiGroup::StayAndGo),
        Self::Pois(PoiGroup::Sights),
        Self::Areas,
        Self::Transport,
        Self::Forecast,
        Self::PackingList,
        Self::Links,
        Self::Notes,
        Self::PostNotes,
    ];

    /// The title in the top border of the box.
    pub(crate) const fn title(self) -> &'static str {
        match self {
            Self::Map => "Map",
            Self::Elevation => "Elevation profile",
            Self::Pois(group) => group.name(),
            Self::Transport => "Transport",
            Self::Areas => "Protected areas",
            Self::WaterGaps => "Water gaps",
            Self::Forecast => "Forecast",
            Self::Links => "Links",
            Self::PackingList => "Packing list",
            Self::Notes => "Notes",
            Self::PostNotes => "Post-trip notes",
        }
    }

    /// `true` for the boxes with a mode inside: `i` enters them, and Esc leaves them.
    const fn has_inside(self) -> bool {
        matches!(
            self,
            Self::Map | Self::Elevation | Self::Pois(_) | Self::Areas | Self::Links
        )
    }

    /// The row and the column of the box in `GRID`. A full-width box is in column 0.
    fn cell(self) -> (usize, usize) {
        GRID.iter()
            .enumerate()
            .find_map(|(row, cells)| {
                cells
                    .iter()
                    .position(|&cell| cell == self)
                    .map(|column| (row, column))
            })
            .unwrap_or_default()
    }

    /// The box after a move of `action` in the grid of two columns, or in the one column of
    /// `grid == false`. `None` gives the focus to the list.
    fn moved(self, action: Action, grid: bool) -> Option<Self> {
        if !grid {
            let index = Self::ALL
                .iter()
                .position(|&each| each == self)
                .unwrap_or_default();
            return Some(match action {
                Action::Down => Self::ALL[(index + 1).min(Self::ALL.len() - 1)],
                Action::Up => Self::ALL[index.saturating_sub(1)],
                Action::Left => return None,
                _ => self,
            });
        }
        let (row, column) = self.cell();
        let cells = GRID[row];
        Some(match action {
            Action::Down => GRID[(row + 1).min(GRID.len() - 1)][column],
            Action::Up => GRID[row.saturating_sub(1)][column],
            Action::Left if column == 1 && cells[0] != cells[1] => cells[0],
            Action::Left => return None,
            Action::Right => cells[1],
            _ => self,
        })
    }
}

/// The inner cursors of the POIs and of the links, so they find their line again after a
/// reload. A POI goes by its OSM id, a link by its id, because their indexes change.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct InnerPlace {
    /// The OSM id and the metre of the POI, because a trail can pass a POI twice.
    poi: Option<(String, u32)>,
    link: Option<LinkId>,
}

impl App {
    /// The POIs of `group` on the track on top, in the order of its box and of the inner cursor.
    /// A POI without a name lists too, because most taps, springs and shelters have none.
    pub(crate) fn listed_pois<'a>(
        &self,
        adventure: &'a Adventure,
        group: PoiGroup,
    ) -> Vec<&'a Poi> {
        self.shown_pois(adventure)
            .map_or_else(Vec::new, |(_, pois)| {
                pois.iter()
                    .filter(|poi| poi.category.group() == group)
                    .collect()
            })
    }

    /// The group of the focused box of POIs, whose list the inner cursor of the POIs reads.
    const fn poi_group(&self) -> Option<PoiGroup> {
        match self.detail_box {
            DetailBox::Pois(group) => Some(group),
            _ => None,
        }
    }

    /// The rows of the box of `group`: the POIs of one category near each other share a row
    /// (`facts::rows`). The inner cursor moves over the rows.
    pub(crate) fn poi_rows<'a>(
        &self,
        adventure: &'a Adventure,
        group: PoiGroup,
    ) -> Vec<Vec<&'a Poi>> {
        facts::rows(
            &self.listed_pois(adventure, group),
            facts::row_m(adventure.activity),
        )
    }

    /// The rows of the focused box of POIs, or none.
    pub(super) fn focused_rows<'a>(&self, adventure: &'a Adventure) -> Vec<Vec<&'a Poi>> {
        self.poi_group()
            .map_or_else(Vec::new, |group| self.poi_rows(adventure, group))
    }

    /// The box with the focus while the details have the focus.
    pub(crate) fn focused_box(&self) -> Option<DetailBox> {
        (self.pane == Pane::Details).then_some(self.detail_box)
    }

    /// The box that the user is inside, while the details have the focus.
    pub(crate) fn inside_box(&self) -> Option<DetailBox> {
        self.focused_box().filter(|_| self.in_box)
    }

    /// The details of another adventure start at the top: the map has the focus.
    pub(super) const fn reset_details(&mut self) {
        self.detail_scroll = 0;
        self.detail_box = DetailBox::Map;
        self.in_box = false;
        self.poi_cursor = 0;
        self.link_cursor = 0;
    }

    /// The lines under the inner cursors, also while the list has the focus.
    pub(super) fn inner_place(&self) -> InnerPlace {
        let Some(adventure) = self.selected() else {
            return InnerPlace::default();
        };
        InnerPlace {
            poi: self
                .focused_rows(adventure)
                .get(self.poi_cursor)
                .and_then(|row| row.first())
                .map(|poi| (poi.osm_id.clone(), poi.at_m)),
            link: adventure.links.get(self.link_cursor).map(|link| link.id),
        }
    }

    /// Puts the inner cursors on `place` again after a reload. A line that went away keeps the
    /// index of the cursor, within the new lines.
    pub(super) fn restore_inner(&mut self, place: &InnerPlace) {
        let Some(adventure) = self.selected() else {
            return;
        };
        let rows = self.focused_rows(adventure);
        let poi_cursor = place
            .poi
            .as_ref()
            .and_then(|(osm_id, at_m)| {
                rows.iter()
                    .position(|row| row.iter().any(|poi| poi.key() == (osm_id, *at_m)))
            })
            .unwrap_or_else(|| self.poi_cursor.min(rows.len().saturating_sub(1)));
        let links = &adventure.links;
        let link_cursor = place
            .link
            .and_then(|id| links.iter().position(|link| link.id == id))
            .unwrap_or_else(|| self.link_cursor.min(links.len().saturating_sub(1)));
        (self.poi_cursor, self.link_cursor) = (poi_cursor, link_cursor);
    }

    /// The keys of the details pane that the boxes take first. `Continue` leaves the action to
    /// the keys of the adventure. A key of one box works only while that box has the focus.
    pub(super) fn box_key(&mut self, action: Action) -> ControlFlow<Option<Command>> {
        if self.pane != Pane::Details {
            return ControlFlow::Continue(());
        }
        if self.in_box {
            return self.inside_key(action);
        }
        let target = self.detail_box;
        match action {
            Action::Up | Action::Down | Action::Left | Action::Right => self.move_focus(action),
            Action::First => self.focus(DetailBox::Map),
            Action::Last => self.focus(DetailBox::PostNotes),
            // Enter has no other use on a box, so it enters the box as `i` does.
            Action::EnterBox | Action::Enter => return ControlFlow::Break(self.enter_box()),
            // `i` and Enter enter a box. `e` edits, and only the notes have an edit outside a box.
            Action::Edit if matches!(target, DetailBox::Notes | DetailBox::PostNotes) => {
                return ControlFlow::Break(self.enter_box());
            }
            // The link keys enter the Links box, so the cursor shows the link that they change.
            // Without a link, only `a` enters, as `:delete` stays out of an empty box.
            Action::Add | Action::Remove | Action::MoveDown | Action::MoveUp
                if target == DetailBox::Links && (action == Action::Add || self.has_links()) =>
            {
                self.in_box = true;
                return self.inside_key(action);
            }
            Action::ZoomIn | Action::ZoomOut | Action::FitMap if target == DetailBox::Map => {
                self.zoom_key(action);
            }
            Action::Fetch
                if matches!(
                    target,
                    DetailBox::Pois(_) | DetailBox::Areas | DetailBox::WaterGaps
                ) =>
            {
                return ControlFlow::Break(self.fetch_key());
            }
            Action::Add
            | Action::Edit
            | Action::Remove
            | Action::MoveDown
            | Action::MoveUp
            | Action::ZoomIn
            | Action::ZoomOut
            | Action::FitMap
            | Action::Fetch
            | Action::MapLayer => {}
            _ => return ControlFlow::Continue(()),
        }
        ControlFlow::Break(None)
    }

    /// Moves the focus to the next box in the direction of `action`, or to the list.
    fn move_focus(&mut self, action: Action) {
        match self.detail_box.moved(action, self.detail_grid) {
            Some(target) => self.focus(target),
            None => self.focus_adventures(),
        }
    }

    /// Gives the focus to `target`. The draw then scrolls to show it. Another box of POIs starts
    /// its inner cursor at the top.
    pub(crate) fn focus(&mut self, target: DetailBox) {
        if target != self.detail_box {
            self.in_box = false;
            self.poi_cursor = 0;
        }
        self.detail_box = target;
        self.detail_follow = true;
    }

    /// `i` or Enter on the focused box: a box with a mode inside takes the keys, a box with a
    /// jump runs it, and a box of the notes opens the prompt of the note, as `e` does there.
    fn enter_box(&mut self) -> Option<Command> {
        let target = self.detail_box;
        match target {
            DetailBox::Transport => return self.open_transport(),
            DetailBox::Forecast => return self.open_weather(),
            DetailBox::PackingList => self.open_list_picker(),
            DetailBox::Notes | DetailBox::PostNotes => {
                let id = self.selected()?.id;
                let note = if target == DetailBox::Notes {
                    NoteKind::Before
                } else {
                    NoteKind::After
                };
                // Ctrl-G in the prompt opens the editor.
                self.note_prompt(id, note);
            }
            DetailBox::Elevation => self.start_marker(),
            _ => {
                self.in_box = target.has_inside();
                self.detail_follow = true;
            }
        }
        None
    }

    /// A key inside a box. Esc and `q` leave the box, and on the map they first close the popup
    /// of a POI. A key that the box does not use does nothing. Only `?`, the view keys of `z` and
    /// the commands go on to the keys of the tab.
    fn inside_key(&mut self, action: Action) -> ControlFlow<Option<Command>> {
        match (self.detail_box, action) {
            // `q` leaves a box as Esc does, so it never quits from inside a box.
            (DetailBox::Map, Action::Back | Action::Quit) if self.poi_focus.is_some() => {
                self.close_popup();
            }
            (_, Action::Back | Action::Quit) => self.in_box = false,
            (
                _,
                Action::Help
                | Action::NextLayer
                | Action::ToggleAreas
                | Action::ToggleLegend
                | Action::ToggleTrails,
            ) => {
                return ControlFlow::Continue(());
            }
            (_, action) if action.is_command_only() => return ControlFlow::Continue(()),
            (DetailBox::Map, Action::Up | Action::Down | Action::Left | Action::Right) => {
                self.pan_key(action);
            }
            (DetailBox::Map, Action::ZoomIn | Action::ZoomOut | Action::FitMap) => {
                self.zoom_key(action);
            }
            (DetailBox::Map, Action::MapLayer) => return ControlFlow::Break(self.next_layer()),
            (DetailBox::Elevation, Action::Left | Action::Right) => self.move_marker(action),
            (DetailBox::Map, Action::Add) => self.toggle_areas(),
            (DetailBox::Map, Action::NextActivity) => self.toggle_trails(),
            (DetailBox::Pois(_) | DetailBox::Areas, Action::Fetch) => {
                return ControlFlow::Break(self.fetch_key());
            }
            (DetailBox::Pois(group), Action::Up | Action::Down | Action::First | Action::Last) => {
                let count = self
                    .selected()
                    .map_or(0, |adventure| self.poi_rows(adventure, group).len());
                self.poi_cursor = inner_move(self.poi_cursor, count, action);
                self.detail_follow = true;
            }
            (DetailBox::Pois(_), Action::Enter) => self.focus_poi(self.poi_cursor),
            (DetailBox::Pois(_) | DetailBox::Map, Action::OpenMaps) => {
                return ControlFlow::Break(self.open_maps_key());
            }
            (DetailBox::Pois(_) | DetailBox::Map, Action::OpenOsm) => {
                return ControlFlow::Break(self.open_osm_key());
            }
            (DetailBox::Pois(_) | DetailBox::Map, Action::OpenWebsite) => {
                return ControlFlow::Break(self.open_website_key());
            }
            (DetailBox::Links, Action::Up | Action::Down | Action::First | Action::Last) => {
                let count = self.selected().map_or(0, |adventure| adventure.links.len());
                self.link_cursor = inner_move(self.link_cursor, count, action);
                self.detail_follow = true;
            }
            (
                DetailBox::Links,
                Action::Add
                | Action::Edit
                | Action::Remove
                | Action::MoveDown
                | Action::MoveUp
                | Action::Enter,
            ) => {
                let Some(adventure) = self.selected().map(|adventure| adventure.id) else {
                    return ControlFlow::Break(None);
                };
                return ControlFlow::Break(self.link_key(adventure, action));
            }
            _ => {}
        }
        ControlFlow::Break(None)
    }

    /// Puts the inner cursor of the links on the link `id`, if the selected adventure has it.
    pub(super) fn show_link(&mut self, id: LinkId) {
        if let Some(index) = self
            .selected()
            .and_then(|adventure| adventure.links.iter().position(|link| link.id == id))
        {
            self.link_cursor = index;
        }
    }

    /// `true` when the selected adventure has a link.
    fn has_links(&self) -> bool {
        self.selected()
            .is_some_and(|adventure| !adventure.links.is_empty())
    }

    /// `:delete`: on the Links box, the link under the cursor, and the box takes the keys. An
    /// empty Links box stays closed, as for `x`. Else `x` of the list: the adventure or the track
    /// on top.
    pub(crate) fn delete_command(&mut self) -> Option<Command> {
        if self.focused_box() != Some(DetailBox::Links) {
            return self.edit_key(Action::Remove);
        }
        if !self.has_links() {
            return None;
        }
        let adventure = self.selected()?.id;
        self.in_box = true;
        self.link_key(adventure, Action::Remove)
    }

    /// `a` adds a link, `e` edits it, `x` removes it after `y`, `J` `K` move it and Enter opens
    /// it. Without a link, only `a` works.
    fn link_key(&mut self, adventure: AdventureId, action: Action) -> Option<Command> {
        if action == Action::Add {
            self.prompt(PromptKind::NewLink(adventure), "");
            return None;
        }
        let link = self.cursor_link()?.clone();
        match action {
            Action::Edit => self.prompt(
                PromptKind::EditLink(adventure, link.id),
                &prompt_text(&link),
            ),
            Action::Remove => self.ask(
                format!("remove the link {}", link.shown_label()),
                QuestionKind::Edit(Edit::RemoveLink(adventure, link.id)),
            ),
            Action::Enter => return Some(Command::Open(link.url)),
            _ => return self.move_link(adventure, &link, action == Action::MoveDown),
        }
        None
    }

    /// The link under the inner cursor, while the user is inside the links.
    pub(crate) fn cursor_link(&self) -> Option<&Link> {
        if self.inside_box() != Some(DetailBox::Links) {
            return None;
        }
        self.selected()?.links.get(self.link_cursor)
    }

    /// The POI of the open keys: inside a box of POIs, the first POI of the row under the cursor,
    /// and inside the map, the POI of the popup.
    pub(crate) fn cursor_poi(&self) -> Option<&Poi> {
        let adventure = self.selected()?;
        match self.inside_box()? {
            DetailBox::Pois(group) => self
                .poi_rows(adventure, group)
                .get(self.poi_cursor)?
                .first()
                .copied(),
            DetailBox::Map => {
                let focus = self.focus_of(adventure.id)?;
                let (_, pois) = self.shown_pois(adventure)?;
                pois.iter().find(|poi| focus.is(poi))
            }
            _ => None,
        }
    }

    /// `J` and `K` move the link one step. At the end, the link stays.
    fn move_link(&self, adventure: AdventureId, link: &Link, down: bool) -> Option<Command> {
        let count = self.selected()?.links.len();
        let position = if down {
            Some(link.position + 1)
                .filter(|&next| usize::try_from(next).is_ok_and(|next| next < count))?
        } else {
            link.position.checked_sub(1)?
        };
        Some(Command::Edit(Edit::ReorderLink(
            adventure, link.id, position,
        )))
    }
}

/// An inner cursor of `count` lines after `j`, `k`, `gg` or `G`.
fn inner_move(cursor: usize, count: usize, action: Action) -> usize {
    let last = count.saturating_sub(1);
    match action {
        Action::Down => (cursor + 1).min(last),
        Action::Up => cursor.saturating_sub(1),
        Action::Last => last,
        _ => 0,
    }
}
