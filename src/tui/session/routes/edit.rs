//! The edits of the Routes tab through the store, one transaction each: the edits of the dialogs,
//! the split of `:split`, the tile layer of `zm`, the packing list of the Packing list box and
//! the merge of `:merge`. The app
//! then takes the new adventures before the next draw.

use anyhow::{Context as _, Result};
use jiff::tz::TimeZone;

use crate::{
    model::{AdventureId, DateRange, KeepPlanned, ListId, MapLayer, TrackKind},
    store::{Shown, Store},
    tracks::{file, import, merge, split, stats},
    tui::{
        links,
        routes::app::{App, Edit},
        session::{editor, routes::Session},
        web::LinkDraft,
    },
};

/// The total and the moving time of a track, and its days.
type KindFacts = ((Option<u32>, Option<u32>), Vec<DateRange>);

/// The times and the days of the only track of `id` as a track of `kind`, from its stored file:
/// only a recording has times and days, as at the import.
fn kind_facts(
    store: &Store,
    id: AdventureId,
    kind: TrackKind,
    zone: &TimeZone,
) -> Result<KindFacts> {
    let other = match kind {
        TrackKind::Planned => TrackKind::Tracked,
        TrackKind::Tracked => TrackKind::Planned,
    };
    let bytes = store
        .track_file(id, other)?
        .context("the GPX file of the track is missing")?;
    let segments = file::segments(&file::read(&bytes)?);
    let timed = kind == TrackKind::Tracked;
    let stats = stats::of_segments(&segments, timed).context("the track has no points")?;
    let days = if timed {
        import::days(&segments, zone)
    } else {
        Vec::new()
    };
    Ok(((stats.total_s, stats.moving_s), days))
}

/// Writes `edit` and returns the id of a new adventure. `shown` is the adventure of the edit with
/// the name on the screen, and the store refuses the write when the row has another name. `zone`
/// gives the days of a split.
fn write(
    store: &Store,
    edit: &Edit,
    shown: Option<&Shown>,
    zone: &TimeZone,
) -> Result<Option<AdventureId>> {
    let shown = |_: &AdventureId| shown.cloned().context("the edit names no adventure");
    match edit {
        Edit::AddAdventure(name) => return store.add_adventure(name).map(Some),
        Edit::Split(id, kind) => return split::split(store, shown(id)?, *kind, zone).map(Some),
        Edit::Rename(id, name) => store.rename_adventure(shown(id)?, name)?,
        Edit::Dates(id, ranges) => store.set_ranges(shown(id)?, ranges)?,
        Edit::Notes(id, kind, stored, text) => store.set_notes(shown(id)?, *kind, stored, text)?,
        Edit::Status(id, status) => store.set_status(shown(id)?, *status)?,
        Edit::Activity(id, activity) => store.set_activity(shown(id)?, *activity)?,
        Edit::Group(id, group) => store.set_group(shown(id)?, *group)?,
        Edit::Outdooractive(id, url) | Edit::ChangeOutdooractive(id, Some(url)) => {
            store.set_outdooractive_url(shown(id)?, url)?;
        }
        Edit::ChangeOutdooractive(id, None) => store.remove_outdooractive_url(shown(id)?)?,
        Edit::RemoveAdventure(id) => store.remove_adventure(shown(id)?)?,
        Edit::RemoveTrack(id, kind) => store.remove_track(shown(id)?, *kind)?,
        Edit::Kind(id, kind) => {
            let (times, days) = kind_facts(store, *id, *kind, zone)?;
            store.set_track_kind(shown(id)?, *kind, times, &days)?;
        }
        Edit::AddLink(id, LinkDraft { label, url }) => {
            store.add_adventure_link(shown(id)?, label, url)?;
        }
        Edit::UpdateLink(id, link, LinkDraft { label, url }) => {
            store.update_adventure_link(shown(id)?, *link, label, url)?;
        }
        Edit::ReorderLink(id, link, position) => {
            store.reorder_adventure_link(shown(id)?, *link, *position)?;
        }
        Edit::RemoveLink(id, link) => store.remove_adventure_link(shown(id)?, *link)?,
    }
    Ok(None)
}

impl Session {
    /// Writes the edit, then loads the adventures again. An error shows in the message row,
    /// changes nothing, and loads the adventures again, because another process can change
    /// them. A failed write of the notes opens their prompt again with the draft. A stored
    /// Outdooractive page opens at once.
    pub(super) fn edit(&mut self, edit: &Edit) {
        let written = edit
            .adventure()
            .map(|id| self.shown(id))
            .transpose()
            .and_then(|shown| write(&self.store, edit, shown.as_ref(), &self.zone));
        if written.is_ok()
            && let Edit::Activity(id, _) = edit
            && self
                .app
                .adventure_by_id(*id)
                .is_some_and(|adventure| adventure.list_id.is_some())
        {
            self.gear_stale = true;
        }
        // The removal is in the store, also when the reload below fails.
        if written.is_ok()
            && let Edit::RemoveAdventure(id) = edit
        {
            self.adventure_gone(*id);
            // The transports of the adventure lost their link, and SQLite can reuse its id.
            self.reload_transports();
        }
        let added = match written {
            Ok(added) => added,
            Err(error) => {
                tracing::warn!(error = %error, "edit an adventure");
                let mut message = format!("The edit failed: {error:#}");
                // The list and the prompt of the notes get what the store holds now.
                self.reload_adventures();
                if let Edit::Notes(id, kind, started, draft) = edit {
                    self.app.notes_failed(*id, *kind, started, draft);
                    message.push_str(". Your text stays in the prompt.");
                }
                self.app.status.error = Some(message);
                return;
            }
        };
        // The edit is in the store, so a failed reload is no failed edit.
        match self.store.adventures() {
            Ok(adventures) => {
                self.app.edited(adventures, edit, added);
                if let Edit::Outdooractive(_, url) = edit {
                    self.open(url);
                }
            }
            Err(error) => {
                tracing::warn!(error = %error, "load the adventures after an edit");
                self.app.status.error =
                    Some(format!("Saved, but the list does not load: {error:#}"));
            }
        }
    }

    /// Opens a web URL. A failure shows in the message row.
    pub(super) fn open(&mut self, url: &str) {
        let status = &mut self.app.status;
        editor::open_url(self.open_url, url, &mut status.text, &mut status.error);
    }

    /// `zm`: stores the next layer, then loads the adventures again. An error shows in the
    /// message row and changes nothing.
    pub(super) fn set_layer(&mut self, id: AdventureId, layer: MapLayer) {
        let stored = self
            .shown(id)
            .and_then(|shown| self.store.set_map_layer(shown, layer))
            .and_then(|()| self.store.adventures());
        match stored {
            Ok(adventures) => self.app.layer_stored(adventures, id),
            Err(error) => {
                tracing::warn!(error = %error, "store the map layer");
                self.app.status.error = Some(format!("The map layer does not change: {error:#}"));
            }
        }
    }

    /// The Packing list box: stores the packing list, then loads the adventures again. An error shows in the
    /// message row and changes nothing.
    pub(super) fn set_list(&mut self, id: AdventureId, list: Option<ListId>) {
        let stored = match list {
            Some(template) => self.copy_list(id, template),
            None => self
                .shown(id)
                .and_then(|shown| self.store.set_packing_list(shown, None)),
        }
        .and_then(|()| self.store.adventures());
        match stored {
            Ok(adventures) => {
                self.app.list_stored(adventures, id);
                if let Some(template) = list.and_then(|list| self.list_name(list)) {
                    self.app.status.text = format!("packing list: a copy of {template}");
                }
            }
            Err(error) => {
                tracing::warn!(error = %error, "store the packing list");
                self.reload_adventures();
                self.app.status.error =
                    Some(format!("The packing list does not change: {error:#}"));
            }
        }
    }

    /// Copies the template as the packing list of `id`, then gives the app the lists with the
    /// copy, so the details name it at once. The Gear tab loads it at the next change of the tab.
    fn copy_list(&mut self, id: AdventureId, template: ListId) -> Result<()> {
        let name = self
            .app
            .adventure_by_id(id)
            .map(App::copy_name)
            .with_context(|| format!("the adventure {} does not exist", id.0))?;
        self.store
            .copy_list_to_adventure(template, &name, self.shown(id)?)?;
        self.gear_stale = true;
        self.app.lists = links::packing_lists(&self.store.load()?);
        Ok(())
    }

    /// The adventure `id` with the name on the screen, so the store refuses a reused id. An
    /// adventure that the screen no longer shows is an error, because its id can belong to a new
    /// adventure.
    fn shown(&self, id: AdventureId) -> Result<Shown> {
        let adventure = self
            .app
            .adventure_by_id(id)
            .context("the adventure is gone")?;
        Ok(Shown {
            id,
            name: Some(adventure.name.clone()),
        })
    }

    /// The name of the list `id` before the copy, for the message of the Packing list box.
    fn list_name(&self, id: ListId) -> Option<String> {
        let list = self.app.lists.iter().find(|list| list.id == id)?;
        Some(list.name.clone())
    }

    /// Reads the transports of the store again, after an edit that moved or unlinked some. An
    /// error keeps the old ones, and the next change of the tab loads them again.
    pub(super) fn reload_transports(&mut self) {
        match self.store.transports() {
            Ok(transports) => self.app.transports = transports,
            Err(error) => tracing::warn!(error = %error, "load the transports"),
        }
    }

    /// The overlap of the lines for the question of `:merge`, as `glisr route merge` shows it. An
    /// error leaves the question without the overlap.
    pub(super) fn merge_overlap(&mut self, from: AdventureId, into: AdventureId) {
        let (Some(source), Some(target)) = (
            self.app.adventure_by_id(from),
            self.app.adventure_by_id(into),
        ) else {
            return;
        };
        match merge::overlaps(&self.store, source, target) {
            Ok(overlap) => self.app.set_merge_overlap(overlap),
            Err(error) => tracing::warn!(error = %error, "read the overlap of a merge"),
        }
    }

    /// The same merge as `glisr route merge`. The adventures load again from the store and the
    /// cursor goes to `into`. An error shows in the message row and changes nothing in the
    /// store. The adventures load again, so a second `:merge` reads the rows of the store.
    pub(super) fn merge(&mut self, from: AdventureId, into: AdventureId, keep: KeepPlanned) {
        let (Some(source), Some(target)) = (
            self.app.adventure_by_id(from).cloned(),
            self.app.adventure_by_id(into).cloned(),
        ) else {
            return;
        };
        if let Err(error) = merge::merge(&self.store, &source, &target, keep, &self.zone) {
            tracing::warn!(error = %error, "merge adventures");
            // Another glisr can have changed the rows, so the next `:merge` must read them fresh.
            self.reload_adventures();
            for id in [from, into] {
                self.app.drop_shapes(id);
            }
            self.app.status.error = Some(format!(
                "The merge failed: {error:#}. glisr loaded the adventures again, M can run again."
            ));
            return;
        }
        self.adventure_gone(from);
        // The merge moved the transport of `from`, so the rows of the gone id must not stay.
        self.reload_transports();
        // The tracks of both adventures changed, so their map draws again.
        self.app.map.reset();
        self.app.map.failed = None;
        // The store has merged. A reload error must not say that the merge failed.
        match self.store.adventures() {
            Ok(adventures) => {
                self.app.merged(adventures, from, into);
                self.app.status.text =
                    format!("merged \"{}\" into \"{}\"", source.name, target.name);
            }
            Err(error) => {
                tracing::warn!(error = %error, "load the adventures after a merge");
                self.app.overlay = None;
                self.app.status.error =
                    Some(format!("Merged, but the list does not load: {error:#}"));
            }
        }
    }
}
