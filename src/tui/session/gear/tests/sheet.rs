//! `:sheet` of the Gear tab: the sheet of the open list. No test opens a browser.

use super::*;
use crate::tui::{command::Command as LineCommand, gear::app::Selection};

#[test]
fn sheet_writes_the_sheet_of_the_open_list_and_opens_it() {
    let (_dir, mut session) = session();
    session.open_sheet = |path| {
        assert_eq!(path.extension().unwrap(), "html");
        Ok(())
    };
    // The closet has no sheet.
    session.tab_command(LineCommand::Sheet, "");
    let error = session.app.status.error.take().unwrap();
    assert!(error.starts_with("No list is open"), "{error}");
    let list = session.app.library.lists[0].clone();
    session.app.select(Selection::List(list.id));
    session.tab_command(LineCommand::Sheet, "");
    let text = session.app.status.text.clone();
    let path = text.strip_prefix("sheet: ").unwrap();
    let html = std::fs::read_to_string(path).unwrap();
    assert!(html.contains("<td class=\"box\">☐</td>"), "{html}");
    // A failed open names the error.
    session.open_sheet = |_| Err(io::Error::other("no browser"));
    session.tab_command(LineCommand::Sheet, "");
    let error = session.app.status.error.clone().unwrap();
    assert!(error.contains("no browser"), "{error}");
}
