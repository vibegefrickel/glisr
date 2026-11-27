//! The cursor in the part below the map: it stops on the heading of the protected areas, each
//! POI, the heading of the notes, the heading of the post-trip notes, the heading of the links
//! and each link. On the heading `Links` and on a link, `a` `e` `x` `J` `K` and Enter work on
//! the links. On a POI, Enter centres the map on it. Elsewhere the keys of the adventure work.

use crate::{
    model::{Adventure, AdventureId, Link, LinkId, NoteKind},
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

/// A line of the part below the map that the cursor can reach.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stop {
    /// The heading of the protected areas.
    Areas,
    /// A POI of the track of the view, by its index in `App::shown_pois`.
    Poi(usize),
    /// The heading of the notes before the trip or after it.
    Notes(NoteKind),
    /// The heading `Links`.
    Links,
    Link(LinkId),
}

/// The line under the cursor of the details, so the cursor finds it again after the stops
/// change: a reload with other POIs, or `Tab` with the POIs of the other track. A POI goes by its
/// OSM id, because its index changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum CursorPlace {
    Stop(Stop),
    Poi(String),
}

impl Stop {
    /// `true` on the heading `Links` and on a link, where the link keys work.
    const fn on_links(self) -> bool {
        matches!(self, Self::Links | Self::Link(_))
    }
}

impl App {
    /// The stops of `adventure`, from the top down. The POIs are those of the track of the
    /// view.
    pub(crate) fn stops(&self, adventure: &Adventure) -> Vec<Stop> {
        let pois = self.shown_pois(adventure).map_or(0, |(_, pois)| pois.len());
        std::iter::once(Stop::Areas)
            .chain((0..pois).map(Stop::Poi))
            .chain([
                Stop::Notes(NoteKind::Before),
                Stop::Notes(NoteKind::After),
                Stop::Links,
            ])
            .chain(adventure.links.iter().map(|link| Stop::Link(link.id)))
            .collect()
    }

    /// The line under the cursor of the details, also while the list has the focus.
    pub(super) fn cursor_place(&self) -> Option<CursorPlace> {
        let adventure = self.selected()?;
        let stops = self.stops(adventure);
        let stop = *stops.get(self.detail_cursor.min(stops.len().saturating_sub(1)))?;
        Some(match stop {
            Stop::Poi(index) => {
                CursorPlace::Poi(self.shown_pois(adventure)?.1.get(index)?.osm_id.clone())
            }
            other => CursorPlace::Stop(other),
        })
    }

    /// Puts the cursor on `place` again after the stops changed. A line that went away keeps
    /// the index of the cursor, within the new stops. A move scrolls to the cursor.
    pub(super) fn restore_cursor(&mut self, place: Option<CursorPlace>) {
        let Some(adventure) = self.selected() else {
            return;
        };
        let stops = self.stops(adventure);
        let wanted = match place {
            Some(CursorPlace::Stop(stop)) => Some(stop),
            Some(CursorPlace::Poi(osm_id)) => self
                .shown_pois(adventure)
                .and_then(|(_, pois)| pois.iter().position(|poi| poi.osm_id == osm_id))
                .map(Stop::Poi),
            None => None,
        };
        let index = wanted
            .and_then(|wanted| stops.iter().position(|stop| *stop == wanted))
            .unwrap_or_else(|| self.detail_cursor.min(stops.len().saturating_sub(1)));
        if index != self.detail_cursor {
            self.detail_cursor = index;
            self.detail_follow = true;
        }
    }

    /// The stop under the cursor of the details. `None` while the list has the focus.
    pub(crate) fn detail_stop(&self) -> Option<Stop> {
        if self.pane != Pane::Details {
            return None;
        }
        let stops = self.stops(self.selected()?);
        stops
            .get(self.detail_cursor.min(stops.len().saturating_sub(1)))
            .copied()
    }

    /// Moves the cursor of the details to `index`. The draw then scrolls to show it.
    pub(super) fn move_detail_cursor(&mut self, index: usize) {
        let count = self
            .selected()
            .map_or(0, |adventure| self.stops(adventure).len());
        self.detail_cursor = index.min(count.saturating_sub(1));
        self.detail_follow = true;
    }

    /// Puts the cursor of the details on the link `id`, if the selected adventure has it.
    pub(super) fn show_link(&mut self, id: LinkId) {
        let index = self.selected().and_then(|adventure| {
            self.stops(adventure)
                .iter()
                .position(|stop| *stop == Stop::Link(id))
        });
        if let Some(index) = index {
            self.move_detail_cursor(index);
        }
    }

    /// `true` when `action` works on the line under the cursor of the details: `e` on the
    /// heading of the notes, Enter on a POI, and the link keys on a link line.
    pub(super) fn detail_takes(&self, action: Action) -> bool {
        match (self.detail_stop(), action) {
            (Some(Stop::Notes(_)), Action::Edit) | (Some(Stop::Poi(_)), Action::Enter) => true,
            (
                Some(stop),
                Action::Add
                | Action::Edit
                | Action::Remove
                | Action::MoveDown
                | Action::MoveUp
                | Action::Enter,
            ) => stop.on_links(),
            _ => false,
        }
    }

    /// A key on the line under the cursor of the details, after `detail_takes`.
    pub(super) fn detail_key(&mut self, action: Action) -> Option<Command> {
        let stop = self.detail_stop()?;
        let adventure = self.selected()?.id;
        match stop {
            Stop::Notes(note) => self.note_prompt(adventure, note),
            Stop::Poi(index) => self.focus_poi(index),
            _ => return self.link_key(adventure, action),
        }
        None
    }

    /// `a` adds a link, `e` edits it, `x` removes it after `y`, `J` `K` move it and Enter opens
    /// it. On the heading `Links`, only `a` works.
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

    /// The link under the cursor of the details.
    pub(crate) fn cursor_link(&self) -> Option<&Link> {
        let Some(Stop::Link(id)) = self.detail_stop() else {
            return None;
        };
        self.selected()?.links.iter().find(|link| link.id == id)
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
