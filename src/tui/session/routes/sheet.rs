//! `:sheet` of the Routes tab: the A4 sheet of the selected adventure. The read of the store runs
//! in the loop. A task fetches the map, writes the files and sends `Msg::SheetWritten`, and the
//! loop then opens the sheet in the browser.

use std::path::PathBuf;

use super::Session;
use crate::{
    http,
    msg::Msg,
    sheet::{self, map::Tiles},
};

/// The wait for the tiles of the map of the sheet.
const TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);

impl Session {
    /// `:sheet`: reads the selected adventure and starts the task that writes its sheet.
    pub(super) fn write_sheet(&mut self) {
        let Some(id) = self.app.selected().map(|adventure| adventure.id) else {
            self.app.status.error = Some("No adventure is selected.".to_owned());
            return;
        };
        let prepared = match sheet::prepare(&self.store, id) {
            Ok(prepared) => prepared,
            Err(error) => {
                self.app.status.error = Some(format!("No sheet: {error:#}"));
                return;
            }
        };
        let client = match http::http_client(TIMEOUT) {
            Ok(client) => client,
            Err(error) => {
                self.app.status.error = Some(format!("No sheet: {error:#}"));
                return;
            }
        };
        let tiles = Tiles {
            client,
            sources: self.tiles.sources.clone(),
            dir: self.tiles.dir.clone(),
            look: self.tiles.look,
        };
        let (dir, zone, tx) = (self.sheets_dir.clone(), self.zone.clone(), self.tx.clone());
        "Writing the sheet …".clone_into(&mut self.app.status.text);
        tokio::spawn(async move {
            let result = sheet::write(&prepared, &tiles, &dir, &zone)
                .await
                .map_err(|error| format!("{error:#}"));
            if tx.send(Msg::SheetWritten(result)).is_err() {
                tracing::debug!("the loop ended before the sheet was written");
            }
        });
    }

    /// The task of `:sheet` ended: the browser opens the sheet, or the status names the error.
    pub(super) fn sheet_written(&mut self, result: Result<PathBuf, String>) -> bool {
        let opened = result.and_then(|path| {
            (self.open_sheet)(&path)
                .map(|()| path.clone())
                .map_err(|error| format!("open {}: {error}", path.display()))
        });
        match opened {
            Ok(path) => {
                self.app.status.text = format!("sheet: {}", path.display());
            }
            Err(error) => self.app.status.error = Some(format!("No sheet: {error}")),
        }
        true
    }
}
