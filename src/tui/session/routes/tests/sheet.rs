//! `:sheet`: the task writes the sheet of the selected adventure, and the loop opens it. A track
//! that does not read gives no sheet. No test opens a viewer.

use super::*;
use crate::http::server::Server;

/// Takes the next `SheetWritten` of the tasks.
async fn sheet_message(messages: &mut mpsc::UnboundedReceiver<Msg>) -> Msg {
    loop {
        let message = messages.recv().await.unwrap();
        if matches!(message, Msg::SheetWritten(_)) {
            return message;
        }
    }
}

#[tokio::test]
async fn sheet_writes_the_sheet_of_the_selected_adventure_and_opens_it() {
    if crate::sheet::pdf::tests::menlo().is_none() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    // A server without tiles: the sheet comes without a map.
    let server = Server::start(Vec::new()).await;
    let (mut session, _ridge, mut messages) = listening_on_ridge(&dir);
    session.tiles.sources = Sources::below(server.base());
    session.sheets_dir = dir.path().join("sheets");
    session.open_sheet = |path| {
        assert_eq!(path.extension().unwrap(), "pdf");
        Ok(())
    };
    session.tab_command(LineCommand::Sheet, "");
    assert_eq!(session.app.status.text, "Writing the sheet …");
    // A second `:sheet` waits for the first.
    session.tab_command(LineCommand::Sheet, "");
    let error = session.app.status.error.take().unwrap();
    assert!(error.starts_with("A sheet is being written"), "{error}");
    let message = sheet_message(&mut messages).await;
    assert!(session.on_message(message));
    let text = session.app.status.text.clone();
    let path = text.strip_prefix("sheet: ").unwrap();
    let pdf = std::fs::read(path).unwrap();
    assert!(pdf.starts_with(b"%PDF"));
    // A failed open names the error.
    session.open_sheet = |_| Err(io::Error::other("no viewer"));
    session.tab_command(LineCommand::Sheet, "");
    let message = sheet_message(&mut messages).await;
    session.on_message(message);
    let error = session.app.status.error.clone().unwrap();
    assert!(error.contains("no viewer"), "{error}");
}

#[tokio::test]
async fn a_track_that_does_not_read_gives_no_sheet() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _ridge, mut messages) = listening_on_ridge(&dir);
    let broken = session
        .app
        .order
        .iter()
        .position(|&index| session.app.adventures[index].name == "Broken")
        .unwrap();
    session.app.select(broken);
    session.tab_command(LineCommand::Sheet, "");
    // The read of the track runs in the task, so the loop shows the status at once.
    assert_eq!(session.app.status.text, "Writing the sheet …");
    let message = sheet_message(&mut messages).await;
    session.on_message(message);
    let error = session.app.status.error.clone().unwrap();
    assert!(error.starts_with("No sheet: "), "{error}");
    assert!(!session.writing_sheet);
}

#[tokio::test]
async fn sheet_without_a_selected_adventure_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _ridge, _messages) = listening_on_ridge(&dir);
    // The filter hides every adventure, so nothing is selected.
    session.app.set_filter("no such adventure");
    session.tab_command(LineCommand::Sheet, "");
    assert_eq!(
        session.app.status.error.as_deref(),
        Some("No adventure is selected.")
    );
    assert!(!session.writing_sheet);
}
