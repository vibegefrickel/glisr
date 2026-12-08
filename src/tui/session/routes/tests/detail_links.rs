//! The links of an adventure inside the box of the links: `a`, `e`, `x`, `J`, `K` and Enter.
//! No test opens a browser.

use std::io;

use super::{
    edits::{answer, prompt_text, stored, type_text},
    key, on_ridge, opened,
};
use crate::{
    model::AdventureId,
    tui::{
        routes::app::{DetailBox, Mode, Pane},
        session::{
            command::{CommandTab, NOTHING_SELECTED},
            routes::{KeyCode, Session},
        },
    },
};

/// The labels of the links of `id` in the store.
fn labels(session: &Session, id: AdventureId) -> Vec<String> {
    stored(session, id)
        .unwrap()
        .links
        .iter()
        .map(|link| link.shown_label().to_owned())
        .collect()
}

/// The keys into the box of the links: the details, six boxes down, `l`, `i`.
const INTO_LINKS: &str = "ljjjjjjli";

/// The id of the link under the inner cursor.
fn cursor_link(session: &Session) -> Option<crate::model::LinkId> {
    session.app.cursor_link().map(|link| link.id)
}

/// Adds two links through the keys: into the box of the links, `a` twice.
fn with_two_links(session: &mut Session) {
    type_text(session, INTO_LINKS);
    assert_eq!(session.app.inside_box(), Some(DetailBox::Links));
    type_text(session, "a");
    assert_eq!(session.app.mode(), Mode::Edit);
    answer(session, "Hut https://hut.example/book");
    type_text(session, "a");
    answer(session, "https://train.example");
}

#[tokio::test]
async fn a_on_the_links_adds_a_link_and_the_cursor_goes_to_it() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, ridge) = on_ridge(&dir);
    with_two_links(&mut session);
    assert_eq!(labels(&session, ridge), ["Hut", "train.example"]);
    let link = stored(&session, ridge).unwrap().links[1].id;
    assert_eq!(cursor_link(&session), Some(link));
    assert_eq!(
        (session.app.pane, session.app.inside_box()),
        (Pane::Details, Some(DetailBox::Links)),
        "the box keeps the focus"
    );
    assert_eq!(session.app.status.text, "link added");
    assert_eq!(
        session.store.adventures().unwrap().len(),
        2,
        "no new adventure"
    );
}

#[tokio::test]
async fn a_link_without_a_url_shows_the_error() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, ridge) = on_ridge(&dir);
    type_text(&mut session, INTO_LINKS);
    type_text(&mut session, "a");
    answer(&mut session, "just a label");
    let error = session.app.status.error.clone().unwrap();
    assert!(error.contains("needs a URL"), "{error}");
    assert!(labels(&session, ridge).is_empty());
}

#[tokio::test]
async fn e_x_j_and_k_on_a_link_edit_remove_and_move_it() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, ridge) = on_ridge(&dir);
    with_two_links(&mut session);
    type_text(&mut session, "e");
    assert_eq!(prompt_text(&session), "https://train.example");
    answer(&mut session, " Train");
    assert_eq!(labels(&session, ridge), ["Hut", "Train"]);
    type_text(&mut session, "K");
    assert_eq!(labels(&session, ridge), ["Train", "Hut"]);
    assert_eq!(session.app.status.text, "link moved");
    // The cursor follows the link to the first place. `K` there changes nothing.
    let train = stored(&session, ridge).unwrap().links[0].id;
    assert_eq!(cursor_link(&session), Some(train));
    type_text(&mut session, "K");
    assert_eq!(labels(&session, ridge), ["Train", "Hut"]);
    type_text(&mut session, "J");
    assert_eq!(labels(&session, ridge), ["Hut", "Train"]);
    type_text(&mut session, "J");
    assert_eq!(
        labels(&session, ridge),
        ["Hut", "Train"],
        "the last link stays"
    );
    type_text(&mut session, "x");
    assert_eq!(session.app.mode(), Mode::Confirm);
    type_text(&mut session, "y");
    assert_eq!(labels(&session, ridge), ["Hut"]);
    assert!(
        stored(&session, ridge).is_some(),
        "x on a link keeps the adventure"
    );
    let hut = stored(&session, ridge).unwrap().links[0].id;
    assert_eq!(cursor_link(&session), Some(hut));
}

#[tokio::test]
async fn enter_on_a_link_opens_it_and_without_a_link_does_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _ridge) = on_ridge(&dir);
    with_two_links(&mut session);
    session.on_event(&key(KeyCode::Enter));
    assert_eq!(opened(), ["https://train.example"]);
    assert_eq!(session.app.status.text, "opened https://train.example");
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _ridge) = on_ridge(&dir);
    type_text(&mut session, INTO_LINKS);
    session.on_event(&key(KeyCode::Enter));
    // `e`, `x`, `J` and `K` find no link and leave the adventure.
    type_text(&mut session, "exJK");
    assert!(opened().is_empty());
    assert_eq!(session.app.overlay, None);
}

#[tokio::test]
async fn delete_on_an_empty_links_box_says_so_and_stays_outside() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _ridge) = on_ridge(&dir);
    type_text(&mut session, "ljjjjjjl");
    assert_eq!(session.app.focused_box(), Some(DetailBox::Links));
    session.delete(true);
    assert_eq!(session.app.status.text, NOTHING_SELECTED);
    assert_eq!(session.app.inside_box(), None);
    assert_eq!(session.app.overlay, None);
}

#[tokio::test]
async fn a_failed_open_shows_the_error() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _ridge) = on_ridge(&dir);
    with_two_links(&mut session);
    session.open_url = |_| Err(io::Error::other("no browser"));
    session.on_event(&key(KeyCode::Enter));
    assert_eq!(
        session.app.status.error.as_deref(),
        Some("cannot open https://train.example: no browser")
    );
}

#[tokio::test]
async fn outside_the_links_the_keys_work_on_the_adventure() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, ridge) = on_ridge(&dir);
    with_two_links(&mut session);
    // `R` inside the links does nothing, and on the focused box it renames the adventure.
    type_text(&mut session, "R");
    assert_eq!(session.app.overlay, None);
    session.on_event(&key(KeyCode::Esc));
    type_text(&mut session, "R");
    assert_eq!(prompt_text(&session), "Ridge");
    session.on_event(&key(KeyCode::Esc));
    // On the box of the post-trip notes, `e` drafts them in the prompt. Only Ctrl-G opens the
    // editor.
    type_text(&mut session, "G");
    assert_eq!(session.app.focused_box(), Some(DetailBox::PostNotes));
    type_text(&mut session, "e");
    assert!(!session.take_editor_pending(), "no editor without Ctrl-G");
    answer(&mut session, "Windy");
    assert_eq!(stored(&session, ridge).unwrap().post_notes, "Windy");
    // The notes stand left of the post-trip notes. On the box of the notes, `x` and `a` do
    // nothing. In the list, `a` adds an adventure.
    type_text(&mut session, "h");
    assert_eq!(session.app.focused_box(), Some(DetailBox::Notes));
    type_text(&mut session, "xa");
    assert_eq!(session.app.overlay, None);
    session.app.focus_adventures();
    type_text(&mut session, "a");
    answer(&mut session, "Coast");
    assert_eq!(session.store.adventures().unwrap().len(), 3);
    assert_eq!(labels(&session, ridge).len(), 2);
}
