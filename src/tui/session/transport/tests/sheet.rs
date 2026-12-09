//! `:sheet` of the Transport tab: the PDF of the right pane. No test opens a viewer.

use super::*;
use crate::tui::{
    command::Command as LineCommand,
    transport::app::{
        Results,
        tests::{found, list_search, ridge_transport},
    },
};

#[test]
fn sheet_writes_the_results_or_the_selected_transport_and_an_empty_pane_is_an_error() {
    if crate::sheet::pdf::tests::menlo().is_none() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages, _id) = session(&dir);
    session.tab_command(LineCommand::Sheet, "");
    let error = session.app.status.error.take().unwrap();
    assert!(error.contains("The right pane is empty"), "{error}");
    session.app.results = Some(Results {
        edges: crate::model::Neighbours::default(),
        search: list_search(),
        found: vec![found("2026-05-18T06:12:00Z", "2026-05-18T08:00:00Z"); 2],
        cursor: 0,
    });
    session.tab_command(LineCommand::Sheet, "");
    assert_eq!(session.app.status.error, None);
    let text = std::mem::take(&mut session.app.status.text);
    let path = text.strip_prefix("sheet: ").unwrap();
    assert!(
        path.ends_with("trips-ashford-example-village.pdf"),
        "{path}"
    );
    assert!(std::fs::read(path).unwrap().starts_with(b"%PDF"));
    // The selected transport wins over the results, as in the right pane.
    session.app.set_transports(vec![ridge_transport(true)]);
    session.app.cursor = 1;
    session.tab_command(LineCommand::Sheet, "");
    assert_eq!(session.app.status.error, None);
    let text = session.app.status.text.clone();
    let path = text.strip_prefix("sheet: ").unwrap();
    assert!(
        !path.ends_with("trips-ashford-example-village.pdf"),
        "{path}"
    );
    assert!(std::fs::read(path).unwrap().starts_with(b"%PDF"));
}
