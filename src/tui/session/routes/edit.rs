//! The edits of the Routes tab through the store, one transaction each. The app then takes the
//! new adventures before the next draw.

use anyhow::Result;

use crate::{
    model::AdventureId,
    store::Store,
    tui::{
        routes::app::Edit,
        session::routes::Session,
        web::{self, LinkDraft},
    },
};

/// Writes `edit` and returns the id of a new adventure.
fn write(store: &Store, edit: &Edit) -> Result<Option<AdventureId>> {
    match edit {
        Edit::AddAdventure(name) => return store.add_adventure(name).map(Some),
        Edit::Rename(id, name) => store.rename_adventure(*id, name)?,
        Edit::Dates(id, days) => store.set_dates(*id, *days)?,
        Edit::Notes(id, kind, text) => store.set_notes(*id, *kind, text)?,
        Edit::Status(id, status) => store.set_status(*id, *status)?,
        Edit::Outdooractive(id, url) | Edit::ChangeOutdooractive(id, Some(url)) => {
            store.set_outdooractive_url(*id, url)?;
        }
        Edit::ChangeOutdooractive(id, None) => store.remove_outdooractive_url(*id)?,
        Edit::RemoveAdventure(id) => store.remove_adventure(*id)?,
        Edit::RemoveTrack(id, kind) => store.remove_track(*id, *kind)?,
        Edit::AddLink(id, LinkDraft { label, url }) => {
            store.add_adventure_link(*id, label, url)?;
        }
        Edit::UpdateLink(_, link, LinkDraft { label, url }) => {
            store.update_adventure_link(*link, label, url)?;
        }
        Edit::ReorderLink(_, link, position) => store.reorder_adventure_link(*link, *position)?,
        Edit::RemoveLink(_, link) => store.remove_adventure_link(*link)?,
    }
    Ok(None)
}

impl Session {
    /// Writes the edit, then loads the adventures again. An error shows in the message row and
    /// changes nothing. A stored Outdooractive page opens at once.
    pub(super) fn edit(&mut self, edit: &Edit) {
        let written = write(&self.store, edit);
        // The removal is in the store, also when the reload below fails.
        if written.is_ok()
            && let Edit::RemoveAdventure(id) = edit
        {
            self.adventure_gone(*id);
            // The trips of the adventure went with it, and SQLite can reuse its id.
            self.reload_trips();
        }
        let result = written.and_then(|added| Ok((self.store.adventures()?, added)));
        match result {
            Ok((adventures, added)) => {
                self.app.edited(adventures, edit, added);
                if let Edit::Outdooractive(_, url) = edit {
                    self.open(url);
                }
            }
            Err(error) => {
                tracing::warn!(error = %error, "edit an adventure");
                self.app.status.error = Some(format!("The edit failed: {error:#}"));
            }
        }
    }

    /// Opens a web URL. A failure shows in the message row.
    pub(super) fn open(&mut self, url: &str) {
        match web::open(self.open_url, url) {
            Ok(text) => self.app.status.text = text,
            Err(error) => self.app.status.error = Some(error),
        }
    }
}
