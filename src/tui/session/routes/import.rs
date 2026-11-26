//! `i` runs the steps of `glisr route import`. A task reads the file and asks Open-Meteo for the
//! missing elevations. The loop asks the question of a track of the same kind. A second task
//! calculates the stats and asks Nominatim for the name of the start. Then the loop writes the
//! track through the store. One import runs at a time.

use std::{path::PathBuf, time::Duration};

use anyhow::{Context, Result};

use crate::{
    http,
    model::{Adventure, AdventureId, AdventureTarget, TrackDraft, TrackKind},
    msg::Msg,
    tracks::{
        import::{self, Join, Prepared, Services},
        summary,
    },
    tui::session::routes::Session,
};

/// The timeout of one request to Open-Meteo or Nominatim.
const TIMEOUT: Duration = Duration::from_secs(30);

/// The base URLs of the web services of the import. A test points them at its server.
pub(super) struct ImportSites {
    pub(super) elevation: String,
    pub(super) reverse: String,
}

impl Default for ImportSites {
    fn default() -> Self {
        Self {
            elevation: crate::tracks::elevation::BASE_URL.to_owned(),
            reverse: crate::geo::reverse::BASE_URL.to_owned(),
        }
    }
}

/// The import of `i` between its steps.
pub(super) struct Pending {
    id: AdventureId,
    kind: TrackKind,
    /// The notes of the elevations, for the text after the save.
    notes: String,
    /// The question of the import. It opens again after another key or `gr` closed it.
    question: Option<String>,
    /// The track that waits for the answer to the question.
    waiting: Option<Prepared>,
    /// The files of the stored track of the kind when the file loaded. The save goes on only
    /// if the store still has them, so a removal or a merge in between does not get lost.
    seen: Option<Vec<String>>,
}

impl Session {
    /// Starts the task that reads `file` and fills its elevations. The task sends
    /// `Msg::ImportLoaded`.
    pub(super) fn start_import(&mut self, id: AdventureId, kind: TrackKind, file: PathBuf) {
        if self.import.is_some() {
            return;
        }
        self.app.import_started(&file);
        self.import = Some(Pending {
            id,
            kind,
            notes: String::new(),
            question: None,
            waiting: None,
            seen: None,
        });
        let elevation = self.import_sites.elevation.clone();
        let reverse = self.import_sites.reverse.clone();
        let tx = self.tx.clone();
        tokio::spawn(async move {
            let result = async {
                let client = http::http_client(TIMEOUT)?;
                let services = services(&client, &elevation, &reverse);
                let mut notes = Vec::new();
                let prepared = import::load(&services, &file, &mut notes).await?;
                let notes = String::from_utf8_lossy(&notes).trim().replace('\n', " ");
                anyhow::Ok((Box::new(prepared), notes))
            }
            .await
            .map_err(|error| format!("{error:#}"));
            if tx.send(Msg::ImportLoaded(result)).is_err() {
                tracing::debug!("the loop ended before the import");
            }
        });
    }

    /// The file is read. A track of the same kind asks first, else the second step starts. An
    /// error or a duplicate ends the import, and nothing changes.
    pub(super) fn import_loaded(
        &mut self,
        result: Result<(Box<Prepared>, String), String>,
    ) -> bool {
        let Some(pending) = self.import.as_mut() else {
            return false;
        };
        let (id, kind) = (pending.id, pending.kind);
        let joined = result.and_then(|(prepared, notes)| {
            pending.notes = notes;
            let adventure = stored_adventure(&self.store, id)?;
            pending.seen = file_names(&adventure, kind);
            import::join(&self.store, Some(&adventure), kind, *prepared)
                .map_err(|error| format!("{error:#}"))
        });
        match joined {
            Ok(Join::Ready(prepared)) => self.start_draft(prepared),
            Ok(Join::Duplicate(text)) => self.end_import(Err(format!("{text} Nothing imported."))),
            Ok(Join::Ask { question, prepared }) => {
                pending.question = Some(question);
                pending.waiting = Some(prepared);
                self.offer_question();
            }
            Err(error) => self.end_import(Err(format!("The import failed: {error}"))),
        }
        true
    }

    /// Opens the question of the import while its track waits for the answer and no dialog
    /// takes the keys. A question that another key closed, for example `gr` of the Gear tab,
    /// opens again.
    pub(super) fn offer_question(&mut self) {
        if self.app.overlay.is_some() {
            return;
        }
        if let Some(question) = self
            .import
            .as_ref()
            .filter(|pending| pending.waiting.is_some())
            .and_then(|pending| pending.question.clone())
        {
            self.app.ask_import(question);
        }
    }

    /// The answer to the question of the import: `y` starts the second step, and a no ends the
    /// import without a change.
    pub(super) fn import_answer(&mut self, yes: bool) {
        let Some(prepared) = self
            .import
            .as_mut()
            .and_then(|pending| pending.waiting.take())
        else {
            return;
        };
        if yes {
            self.start_draft(prepared);
        } else {
            self.end_import(Ok("Nothing imported.".to_owned()));
        }
    }

    /// Starts the task that calculates the stats and asks for the name of the start. The task
    /// sends `Msg::ImportDrafted`.
    fn start_draft(&mut self, prepared: Prepared) {
        let Some(pending) = &self.import else {
            return;
        };
        let kind = pending.kind;
        let adventure = match stored_adventure(&self.store, pending.id) {
            Ok(adventure) => adventure,
            Err(error) => return self.end_import(Err(format!("The import failed: {error}"))),
        };
        let elevation = self.import_sites.elevation.clone();
        let reverse = self.import_sites.reverse.clone();
        let zone = self.zone.clone();
        let tx = self.tx.clone();
        tokio::spawn(async move {
            let result = async {
                let client = http::http_client(TIMEOUT)?;
                let services = services(&client, &elevation, &reverse);
                import::draft(&services, Some(&adventure), kind, &zone, prepared)
                    .await
                    .map(Box::new)
            }
            .await
            .map_err(|error| format!("{error:#}"));
            if tx.send(Msg::ImportDrafted(result)).is_err() {
                tracing::debug!("the loop ended before the import");
            }
        });
    }

    /// Writes the track into its adventure and loads the adventures again. The message row
    /// shows the stats. An error shows there and changes nothing.
    pub(super) fn import_drafted(&mut self, result: Result<Box<TrackDraft>, String>) -> bool {
        let Some(pending) = self.import.take() else {
            return false;
        };
        let draft = match result {
            Ok(draft) => draft,
            Err(error) => {
                self.end_import(Err(format!("The import failed: {error}")));
                return true;
            }
        };
        if let Err(error) = self.unchanged(&pending) {
            self.end_import(Err(error));
            return true;
        }
        let target = AdventureTarget::Existing(pending.id);
        if let Err(error) = self.store.save_track(&target, &draft) {
            tracing::warn!(error = %error, "save an imported track");
            self.end_import(Err(format!("The import failed: {error:#}")));
            return true;
        }
        match self.store.adventures() {
            Ok(adventures) => {
                let text = imported_text(&adventures, &pending, &draft);
                self.app.imported(adventures, pending.id, text);
                self.follow_selection();
            }
            Err(error) => {
                tracing::warn!(error = %error, "load the adventures after an import");
                self.end_import(Err(format!(
                    "Imported, but the list does not load: {error:#}"
                )));
            }
        }
        true
    }

    /// `Ok` when the stored track of the kind still has the files that the read of the file
    /// saw. A removal or a merge in between makes the joined file old.
    fn unchanged(&self, pending: &Pending) -> Result<(), String> {
        let adventure = stored_adventure(&self.store, pending.id)
            .map_err(|error| format!("The import failed: {error}"))?;
        if file_names(&adventure, pending.kind) == pending.seen {
            return Ok(());
        }
        Err(format!(
            "The {} track of \"{}\" changed during the import. Nothing imported.",
            pending.kind.key(),
            adventure.name
        ))
    }

    /// The import ends without a change to the store.
    fn end_import(&mut self, result: Result<String, String>) {
        self.import = None;
        self.app.import_ended(result);
    }
}

/// The services of a task, without a pause: the tab imports one file.
const fn services<'a>(
    client: &'a reqwest::Client,
    elevation: &'a str,
    reverse: &'a str,
) -> Services<'a> {
    Services {
        client,
        elevation,
        reverse,
        pause: Duration::ZERO,
    }
}

/// The files of the track of `kind`, or `None` without that track.
fn file_names(adventure: &Adventure, kind: TrackKind) -> Option<Vec<String>> {
    adventure.track(kind).map(|track| track.file_names.clone())
}

/// The adventure `id` as the store has it now. The user can remove it while a task runs.
fn stored_adventure(store: &crate::store::Store, id: AdventureId) -> Result<Adventure, String> {
    let found: Result<Adventure> = store.adventures().and_then(|adventures| {
        adventures
            .into_iter()
            .find(|adventure| adventure.id == id)
            .context("the adventure is gone")
    });
    found.map_err(|error| format!("{error:#}"))
}

/// The notice after the save: the track, the adventure, the stats and the notes of the
/// elevations.
fn imported_text(adventures: &[Adventure], pending: &Pending, draft: &TrackDraft) -> String {
    let name = adventures
        .iter()
        .find(|adventure| adventure.id == pending.id)
        .map_or_else(String::new, |adventure| adventure.name.clone());
    let mut text = format!(
        "imported the {} track into \"{name}\": {}",
        pending.kind.key(),
        summary(&draft.stats)
    );
    if !pending.notes.is_empty() {
        text.push_str(" · ");
        text.push_str(&pending.notes);
    }
    text
}
