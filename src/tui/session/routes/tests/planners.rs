//! The links of an adventure in the details (`a` `e` `x` `J` `K` Enter on a link line), and the
//! planners: `oa` for Outdooractive and `ob` for brouter-web. No test opens a browser.

use std::{cell::RefCell, io};

use super::{
    edits::{answer, prompt_text, stored, type_text},
    key, session,
};
use crate::{
    model::{AdventureId, TrackKind},
    tracks::brouter,
    tui::{
        routes::app::{Mode, Pane, Stop},
        session::routes::{KeyCode, Session},
    },
};

thread_local! {
    /// The URLs that `record_open` got, in place of a browser.
    static OPENED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// Records the URL and opens nothing.
#[expect(
    clippy::unnecessary_wraps,
    reason = "the opener of the session returns a result"
)]
fn record_open(url: &str) -> io::Result<()> {
    OPENED.with(|opened| opened.borrow_mut().push(url.to_owned()));
    Ok(())
}

/// The URLs that the session opened since the last call.
fn opened() -> Vec<String> {
    OPENED.with(RefCell::take)
}

/// The session on "Ridge" with the recorder of the URLs.
fn on_ridge(dir: &tempfile::TempDir) -> (Session, AdventureId) {
    let (mut session, _messages) = session(dir);
    session.open_url = record_open;
    opened();
    type_text(&mut session, "j");
    let ridge = session.app.selected().unwrap().id;
    (session, ridge)
}

/// The labels of the links of `id` in the store.
fn labels(session: &Session, id: AdventureId) -> Vec<String> {
    stored(session, id)
        .unwrap()
        .links
        .iter()
        .map(|link| link.shown_label().to_owned())
        .collect()
}

/// Adds two links through the keys: the details, `G` to the heading `Links`, `a` twice.
fn with_two_links(session: &mut Session) {
    type_text(session, "lG");
    assert_eq!(session.app.detail_stop(), Some(Stop::Links));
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
    assert_eq!(session.app.detail_stop(), Some(Stop::Link(link)));
    assert_eq!(
        session.app.pane,
        Pane::Details,
        "the details keep the focus"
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
    type_text(&mut session, "lGa");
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
    assert_eq!(session.app.detail_stop(), Some(Stop::Link(train)));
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
    assert_eq!(session.app.detail_stop(), Some(Stop::Link(hut)));
}

#[tokio::test]
async fn enter_on_a_link_opens_it_and_on_the_heading_does_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _ridge) = on_ridge(&dir);
    with_two_links(&mut session);
    session.on_event(&key(KeyCode::Enter));
    assert_eq!(opened(), ["https://train.example"]);
    assert_eq!(session.app.status.text, "opened https://train.example");
    type_text(&mut session, "kk");
    assert_eq!(session.app.detail_stop(), Some(Stop::Links));
    session.on_event(&key(KeyCode::Enter));
    // `e`, `x`, `J` and `K` on the heading find no link and leave the adventure.
    type_text(&mut session, "exJK");
    assert!(opened().is_empty());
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
async fn off_the_links_the_keys_work_on_the_adventure() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, ridge) = on_ridge(&dir);
    with_two_links(&mut session);
    // `R` and `D` on a link line still work on the adventure.
    type_text(&mut session, "R");
    assert_eq!(prompt_text(&session), "Ridge");
    session.on_event(&key(KeyCode::Esc));
    // On the heading of the post-trip notes, `e` drafts them in every view.
    type_text(&mut session, "gg");
    type_text(&mut session, "jj");
    type_text(&mut session, "e");
    answer(&mut session, "Windy");
    assert_eq!(stored(&session, ridge).unwrap().post_notes, "Windy");
    // On the heading of the notes, `x` asks for the adventure and `a` adds an adventure.
    type_text(&mut session, "k");
    assert_eq!(
        session.app.detail_stop(),
        Some(Stop::Notes(crate::model::NoteKind::Before))
    );
    type_text(&mut session, "x");
    session.on_event(&key(KeyCode::Esc));
    type_text(&mut session, "a");
    answer(&mut session, "Coast");
    assert_eq!(session.store.adventures().unwrap().len(), 3);
    assert_eq!(labels(&session, ridge).len(), 2);
}

#[tokio::test]
async fn o_a_asks_for_the_page_checks_it_stores_it_and_opens_it() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, ridge) = on_ridge(&dir);
    type_text(&mut session, "oa");
    assert_eq!(session.app.mode(), Mode::Edit);
    answer(&mut session, "https://example.org/tour");
    let error = session.app.status.error.clone().unwrap();
    assert!(error.contains("outdooractive.com"), "{error}");
    type_text(&mut session, "oa");
    answer(&mut session, "ftp://www.outdooractive.com/x");
    assert!(session.app.status.error.is_some());
    assert_eq!(stored(&session, ridge).unwrap().outdooractive_url, None);
    let url = "https://www.outdooractive.com/en/route/hiking/ridge/1234/";
    type_text(&mut session, "oa");
    answer(&mut session, url);
    assert_eq!(
        stored(&session, ridge)
            .unwrap()
            .outdooractive_url
            .as_deref(),
        Some(url)
    );
    let link = stored(&session, ridge).unwrap().links.pop().unwrap();
    assert_eq!(
        (link.label.as_str(), link.url.as_str()),
        ("Outdooractive planned", url)
    );
    assert_eq!(session.app.adventure_by_id(ridge).unwrap().links.len(), 1);
    assert_eq!(opened(), [url]);
    // The second `oa` opens the stored page at once.
    type_text(&mut session, "oa");
    assert_eq!(session.app.overlay, None);
    assert_eq!(opened(), [url]);
}

#[tokio::test]
async fn o_b_opens_brouter_web_at_the_planned_track() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, ridge) = on_ridge(&dir);
    type_text(&mut session, "ob");
    let adventure = stored(&session, ridge).unwrap();
    let expected = brouter::of_adventure(&adventure, "hiking-mountain").unwrap();
    assert_eq!(opened(), std::slice::from_ref(&expected));
    assert!(expected.contains("&lonlats="), "{expected}");
    assert!(expected.ends_with("&profile=hiking-mountain"), "{expected}");
    // Without the planned track, the map centres on the start of the tracked track.
    session.on_event(&key(KeyCode::Tab));
    type_text(&mut session, "xy");
    type_text(&mut session, "ob");
    let start = adventure.track(TrackKind::Tracked).unwrap().stats.start;
    assert_eq!(opened(), [brouter::url(start, &[], "hiking-mountain")]);
}

#[tokio::test]
async fn o_b_without_a_track_asks_for_coordinates_and_the_profile_comes_from_the_config() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _ridge) = on_ridge(&dir);
    "trekking".clone_into(&mut session.app.brouter_profile);
    type_text(&mut session, "a");
    answer(&mut session, "Coast");
    type_text(&mut session, "ob");
    assert_eq!(session.app.mode(), Mode::Edit);
    answer(&mut session, "Leipzig");
    let error = session.app.status.error.clone().unwrap();
    assert!(error.contains("two numbers"), "{error}");
    type_text(&mut session, "ob");
    answer(&mut session, "51.3396, 12.3713");
    assert_eq!(
        opened(),
        ["https://brouter.de/brouter-web/#map=12/51.339600/12.371300/standard&profile=trekking"]
    );
}
