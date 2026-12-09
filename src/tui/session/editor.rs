//! The glue that the tab sessions share: Ctrl-G in a text field, the open of a web URL and of a
//! written sheet, and the task of a place search. The crate `tuilibr` holds the editor, the lend
//! and the glue between them (`text_field::editor::edit_field`).

use ratatui::{Terminal, backend::Backend};
use tuilibr::{
    terminal::LendError,
    text_field::{
        TextField,
        editor::{Edited, edit_field},
    },
};

use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use tokio::sync::mpsc;

use crate::{
    geo::search::{self, Hit},
    http,
    msg::Msg,
    tui::{
        session::task,
        web::{self, OpenUrl},
    },
};

/// After Ctrl-G: `lend` gives the terminal to the editor with the text of the field with the
/// focus. A failed editor keeps the text and shows the error. The editor draws over the screen,
/// so the caller sends the pictures again. `take` gets the new text. The result is the error.
pub(super) fn run_editor<B: Backend>(
    terminal: &mut Terminal<B>,
    lend: &mut impl FnMut(
        &mut Terminal<B>,
        &mut dyn FnMut() -> Edited,
    ) -> Result<Edited, LendError<Edited>>,
    edit_text: fn(&str, bool) -> Edited,
    field: Option<(String, bool)>,
    take: impl FnOnce(String),
) -> Option<String> {
    let (text, multi_line) = field?;
    let mut field = TextField::from(text);
    let result = edit_field(terminal, lend, edit_text, &mut field, multi_line);
    if result.changed {
        take(field.text().to_owned());
    }
    if let Some(message) = &result.error {
        tracing::warn!(error = %message, "the editor of Ctrl-G");
    }
    result.error
}

/// Opens a web URL. A failure goes to the message row.
pub(super) fn open_url(open: OpenUrl, url: &str, text: &mut String, error: &mut Option<String>) {
    match web::open(open, url) {
        Ok(opened) => *text = opened,
        Err(failed) => *error = Some(failed),
    }
}

/// Opens the sheet that `written` names with `open`, and writes the notice or the error.
pub(super) fn open_sheet(
    open: fn(&Path) -> std::io::Result<()>,
    written: Result<PathBuf, String>,
    status: (&mut String, &mut Option<String>),
) {
    let (text, error) = status;
    let opened = written.and_then(|path| {
        open(&path)
            .map(|()| path.clone())
            .map_err(|failure| format!("open {}: {failure}", path.display()))
    });
    match opened {
        Ok(path) => *text = format!("sheet: {}", path.display()),
        Err(failure) => *error = Some(format!("No sheet: {failure}")),
    }
}

/// The wait for the answer of one place search.
const SEARCH_TIMEOUT: Duration = Duration::from_secs(10);

/// Asks the offline places and the place search of Open-Meteo at `site` for `query` in a task.
/// `message` makes the `Msg` of the tab from the query and the hits.
pub(super) fn spawn_place_search(
    tx: mpsc::UnboundedSender<Msg>,
    site: String,
    query: String,
    message: fn(String, Result<Vec<Hit>, String>) -> Msg,
    offline: Option<crate::offline::Source>,
) {
    tokio::spawn(async move {
        let text = query.clone();
        let result = task::caught(async move {
            // The read of the offline file blocks, so it runs on a thread of the blocking pool.
            let read = text.clone();
            let (local, ask_web) = task::blocking(move || {
                Ok::<_, String>(crate::geo::local::search(offline.as_ref(), &read))
            })
            .await
            .map_err(anyhow::Error::msg)?;
            if !ask_web {
                return Ok(local);
            }
            let client = http::http_client(SEARCH_TIMEOUT)?;
            match search::search(&client, &site, &text).await {
                Ok(web) => Ok(crate::geo::local::merge(local, web)),
                Err(error) if local.is_empty() => Err(error),
                // The local hits stand when the geocoder fails.
                Err(_) => Ok(local),
            }
        })
        .await;
        if tx.send(message(query, result)).is_err() {
            tracing::debug!("the loop ended before the place search");
        }
    });
}
