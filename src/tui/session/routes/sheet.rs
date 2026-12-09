//! `:sheet` of the Routes tab: the A4 sheet of the selected adventure. A task reads the store,
//! fetches the map, writes the files and sends `Msg::SheetWritten`, and the loop then opens the
//! PDF of the sheet.

use std::path::PathBuf;

use super::Session;
use crate::tui::session::{editor, task};
use crate::{
    http,
    msg::Msg,
    sheet::{self, map::Tiles},
};

/// The wait for the tiles of the map of the sheet.
const TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);

impl Session {
    /// `:sheet`: starts the task that reads the selected adventure and writes its sheet.
    pub(super) fn write_sheet(&mut self) {
        if self.writing_sheet {
            self.app.status.error = Some("A sheet is being written. Wait for it.".to_owned());
            return;
        }
        let Some(id) = self.app.selected().map(|adventure| adventure.id) else {
            self.app.status.error = Some("No adventure is selected.".to_owned());
            return;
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
            blocked: self.tiles.blocked.clone(),
            offline: self.offline.clone(),
        };
        let store = self.store.clone();
        let cache = self.tiles.clone();
        let (dir, zone, tx) = (self.sheets_dir.clone(), self.zone.clone(), self.tx.clone());
        "Writing the sheet …".clone_into(&mut self.app.status.text);
        self.writing_sheet = true;
        tokio::spawn(async move {
            let result = task::caught(async move {
                // The read of the store parses the GPX file: no work for the loop.
                let prepared = task::blocking(move || sheet::prepare(&store, id))
                    .await
                    .map_err(anyhow::Error::msg)?;
                sheet::write(&prepared, &tiles, &dir, &zone).await
            })
            .await;
            if tx.send(Msg::SheetWritten(result)).is_err() {
                tracing::debug!("the loop ended before the sheet was written");
            }
            // The sheet asks for the tiles one level above the fit, up to 4 maps, so the cache
            // can pass its cap.
            super::map::trim(cache).await;
        });
    }

    /// The task of `:sheet` ended: the viewer opens the PDF, or the status names the error.
    pub(super) fn sheet_written(&mut self, result: Result<PathBuf, String>) -> bool {
        self.writing_sheet = false;
        let status = &mut self.app.status;
        editor::open_sheet(
            self.open_sheet,
            result,
            (&mut status.text, &mut status.error),
        );
        true
    }
}
