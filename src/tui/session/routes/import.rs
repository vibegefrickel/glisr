//! `:import` runs the steps of `glisr route import`. A task reads the file, asks Open-Meteo for the
//! missing elevations and joins the file with the stored track outside the loop. The loop asks
//! the question of a track of the same kind. A second task calculates the stats and asks
//! Nominatim for the name of the start. Then the loop writes the track through the store. One
//! import runs at a time.

use std::{path::PathBuf, time::Duration};

use crate::{
    http,
    model::{Adventure, AdventureId, AdventureTarget, TrackDraft, TrackKind},
    msg::Msg,
    tracks::{
        import::{self, Join, Loaded, Prepared, Seen, Services},
        summary,
    },
    tui::session::routes::Session,
};

/// The error of an import whose adventure went away. SQLite gives the id of the newest
/// removed adventure to the next new one, so the import must not go on with the id.
const GONE: &str = "The import failed: the adventure is gone. Nothing imported.";

/// The timeout of one request to Open-Meteo or Nominatim.
const TIMEOUT: Duration = Duration::from_secs(30);

/// The base URLs of the web services of the import. A test points them at its server.
pub(super) struct ImportSites {
    pub(super) elevation: String,
    pub(super) reverse: String,
    /// The offline file for the elevations and the regions.
    pub(super) offline: Option<crate::offline::Source>,
}

impl Default for ImportSites {
    fn default() -> Self {
        Self {
            elevation: crate::tracks::elevation::BASE_URL.to_owned(),
            reverse: crate::geo::reverse::BASE_URL.to_owned(),
            offline: None,
        }
    }
}

/// The import of `:import` between its steps.
pub(super) struct Pending {
    id: AdventureId,
    kind: TrackKind,
    /// The notes of the elevations, for the text after the save.
    notes: String,
    /// The days that a second tracked file skips and adds, for the text after the save.
    days: Option<String>,
    /// The question of the import. It opens again after another key or `gr` closed it.
    question: Option<String>,
    /// The track that waits for the answer to the question.
    waiting: Option<Prepared>,
    /// The adventure as the join saw it. The draft reads its region, and the error text its
    /// name.
    adventure: Option<Adventure>,
    /// The stored track of the kind when the file joined. The save goes on only if the store
    /// still has it, so a removal, a merge or a second import in between does not get lost.
    seen: Option<Seen>,
    /// The user removed the adventure, or merged it into another. The next step ends the
    /// import.
    gone: bool,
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
            days: None,
            question: None,
            waiting: None,
            adventure: None,
            seen: None,
            gone: false,
        });
        let elevation = self.import_sites.elevation.clone();
        let reverse = self.import_sites.reverse.clone();
        let offline = self.import_sites.offline.clone();
        let store = self.store.clone();
        let zone = self.zone.clone();
        let tx = self.tx.clone();
        tokio::spawn(async move {
            let result = async {
                let client = http::http_client(TIMEOUT)?;
                let services = services(&client, &elevation, &reverse, offline.as_ref());
                let mut notes = Vec::new();
                let prepared = import::load(&services, &file, &mut notes).await?;
                let notes = String::from_utf8_lossy(&notes).trim().replace('\n', " ");
                // The join reads, parses and writes the stored GPX file: no work for the loop.
                tokio::task::spawn_blocking(move || {
                    import::join_stored(&store, id, kind, &zone, prepared, notes).map(Box::new)
                })
                .await?
            }
            .await
            .map_err(|error| format!("{error:#}"));
            if tx.send(Msg::ImportLoaded(result)).is_err() {
                tracing::debug!("the loop ended before the import");
            }
        });
    }

    /// The task read and joined the file. A track of the same kind asks first, else the second
    /// step starts. An error, a duplicate or a gone adventure ends the import, and nothing changes.
    pub(super) fn import_loaded(&mut self, result: Result<Box<Loaded>, String>) -> bool {
        let Some(pending) = self.import.as_mut() else {
            return false;
        };
        if pending.gone {
            self.end_import(Err(GONE.to_owned()));
            return true;
        }
        let loaded = match result {
            Ok(loaded) => *loaded,
            Err(error) => {
                self.end_import(Err(format!("The import failed: {error}")));
                return true;
            }
        };
        pending.notes = loaded.notes;
        pending.seen = loaded.seen;
        pending.adventure = Some(loaded.adventure);
        match loaded.join {
            Join::Ready(prepared) => self.start_draft(prepared),
            Join::Duplicate(text) => self.end_import(Err(format!("{text} Nothing imported."))),
            Join::Ask { question, prepared } => {
                pending.question = Some(question);
                pending.waiting = Some(prepared);
                self.offer_question();
            }
        }
        true
    }

    /// The user removed the adventure `id`, or merged it into another. The loop tells the
    /// Transport tab. A pending import into `id` ends: at once when it waits for an answer, else
    /// after the step of its task.
    pub(super) fn adventure_gone(&mut self, id: AdventureId) {
        self.removed.push(id);
        let Some(pending) = self.import.as_mut().filter(|pending| pending.id == id) else {
            return;
        };
        pending.gone = true;
        if pending.waiting.take().is_some() {
            self.end_import(Err(GONE.to_owned()));
        }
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
        let Some(pending) = self.import.as_mut() else {
            return;
        };
        pending.days = prepared.note().map(str::to_owned);
        let kind = pending.kind;
        let adventure = pending.adventure.clone();
        let elevation = self.import_sites.elevation.clone();
        let reverse = self.import_sites.reverse.clone();
        let offline = self.import_sites.offline.clone();
        let zone = self.zone.clone();
        let tx = self.tx.clone();
        tokio::spawn(async move {
            let result = async {
                let client = http::http_client(TIMEOUT)?;
                let services = services(&client, &elevation, &reverse, offline.as_ref());
                import::draft(&services, adventure.as_ref(), kind, &zone, prepared)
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
        if pending.gone {
            self.end_import(Err(GONE.to_owned()));
            return true;
        }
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

    /// `Ok` when the stored track of the kind still has the files and the GPX file that the
    /// join saw. A removal, a merge or a second import in between makes the joined file old.
    fn unchanged(&self, pending: &Pending) -> Result<(), String> {
        let now = Seen::now(&self.store, pending.id, pending.kind)
            .map_err(|error| format!("The import failed: {error:#}"))?;
        if now == pending.seen {
            return Ok(());
        }
        let name = pending
            .adventure
            .as_ref()
            .map_or("", |adventure| adventure.name.as_str());
        Err(format!(
            "The {} track of \"{name}\" changed during the import. Nothing imported.",
            pending.kind.key(),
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
    offline: Option<&'a crate::offline::Source>,
) -> Services<'a> {
    Services {
        client,
        elevation,
        reverse,
        pause: Duration::ZERO,
        offline,
    }
}

/// The notice after the save: the track, the adventure, the stats, the days that the file
/// skipped and added, and the notes of the elevations.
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
    let days = pending.days.as_deref().unwrap_or_default();
    for note in [days, pending.notes.as_str()] {
        if !note.is_empty() {
            text.push_str(" · ");
            text.push_str(note);
        }
    }
    text
}
