//! The rule of `Tab`: another selected adventure starts with the view "both".

use super::*;
use crate::tui::routes::app::View;

/// The session on "Broken" with the view "planned".
fn on_broken_planned(dir: &tempfile::TempDir) -> Session {
    let (mut session, _messages) = session(dir);
    assert_eq!(session.app.selected().unwrap().name, "Broken");
    session.on_event(&key(KeyCode::Tab));
    assert_eq!(session.app.view, View::Planned);
    session
}

#[tokio::test]
async fn j_and_k_put_the_view_back_to_both() {
    let dir = tempfile::tempdir().unwrap();
    let mut session = on_broken_planned(&dir);
    session.on_event(&key(KeyCode::Char('j')));
    assert_eq!(session.app.selected().unwrap().name, "Ridge");
    assert_eq!(session.app.view, View::Both);
    session.on_event(&key(KeyCode::Tab));
    session.on_event(&key(KeyCode::Tab));
    assert_eq!(session.app.view, View::Tracked);
    // A key that keeps the adventure keeps the view.
    session.on_event(&key(KeyCode::Char('j')));
    assert_eq!(session.app.selected().unwrap().name, "Ridge");
    assert_eq!(session.app.view, View::Tracked);
    session.on_event(&key(KeyCode::Char('k')));
    assert_eq!(session.app.selected().unwrap().name, "Broken");
    assert_eq!(session.app.view, View::Both);
}

#[tokio::test]
async fn back_on_the_first_adventure_the_view_is_both_again() {
    let dir = tempfile::tempdir().unwrap();
    let mut session = on_broken_planned(&dir);
    session.on_event(&key(KeyCode::Char('j')));
    session.on_event(&key(KeyCode::Char('k')));
    assert_eq!(session.app.selected().unwrap().name, "Broken");
    assert_eq!(session.app.view, View::Both);
}

#[tokio::test]
async fn the_filter_and_gr_put_the_view_back_to_both() {
    let dir = tempfile::tempdir().unwrap();
    let mut session = on_broken_planned(&dir);
    press(&mut session, "/Ridge");
    assert_eq!(session.app.selected().unwrap().name, "Ridge");
    assert_eq!(session.app.view, View::Both);
    // Esc clears the filter, and the cursor goes to the first adventure.
    session.on_event(&key(KeyCode::Esc));
    assert_eq!(session.app.selected().unwrap().name, "Broken");
    session.on_event(&key(KeyCode::Tab));
    assert_eq!(session.app.view, View::Planned);
    let ridge = session
        .app
        .adventures
        .iter()
        .find(|adventure| adventure.name == "Ridge")
        .unwrap()
        .id;
    session.open_adventure(ridge);
    assert_eq!(session.app.selected().unwrap().id, ridge);
    assert_eq!(session.app.view, View::Both);
}
