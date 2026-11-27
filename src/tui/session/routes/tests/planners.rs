//! The links of an adventure in the details (`a` `e` `x` `J` `K` Enter on a link line), and the
//! planners: `oa` and `oA` for Outdooractive and `ob` for brouter-web. No test opens a browser,
//! and the place search of `ob` asks the test server.

use std::{cell::RefCell, io, time::Duration};

use tokio::sync::mpsc;

use super::{
    edits::{answer, clear_prompt, prompt_text, stored, type_text},
    key, session,
};
use crate::{
    http::server::{Reply, Server},
    model::{AdventureId, TrackKind},
    msg::Msg,
    tracks::brouter,
    tui::{
        routes::app::{Mode, Overlay, Pane, Stop},
        session::routes::{KeyCode, Session},
    },
};

/// The answer of the place search of Open-Meteo for "Leipzig", with eight hits.
const LEIPZIG: &str = include_str!("../../../../geo/fixtures/search_leipzig.json");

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
    let (session, ridge, _messages) = listening_on_ridge(dir);
    (session, ridge)
}

/// The session on "Ridge" and the messages of its tasks.
fn listening_on_ridge(
    dir: &tempfile::TempDir,
) -> (Session, AdventureId, mpsc::UnboundedReceiver<Msg>) {
    let (mut session, messages) = session(dir);
    session.open_url = record_open;
    opened();
    type_text(&mut session, "j");
    let ridge = session.app.selected().unwrap().id;
    (session, ridge, messages)
}

/// Hands the messages of the tasks to the session until the answer of the place search came.
async fn until_places(session: &mut Session, messages: &mut mpsc::UnboundedReceiver<Msg>) {
    loop {
        let message = tokio::time::timeout(Duration::from_secs(20), messages.recv())
            .await
            .unwrap()
            .unwrap();
        let places = matches!(message, Msg::PlacesFound { .. });
        session.on_message(message);
        if places {
            return;
        }
    }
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
    let tracked = adventure.track(TrackKind::Tracked).unwrap().stats;
    let view = brouter::View::fit(tracked.south_west, tracked.north_east);
    assert_eq!(opened(), [brouter::url(view, &[], "hiking-mountain")]);
}

#[tokio::test]
async fn o_b_without_a_track_takes_coordinates_and_the_profile_comes_from_the_config() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _ridge) = on_ridge(&dir);
    "trekking".clone_into(&mut session.app.brouter_profile);
    type_text(&mut session, "a");
    answer(&mut session, "Coast");
    type_text(&mut session, "ob");
    assert_eq!(session.app.mode(), Mode::Edit);
    assert!(prompt_text(&session).is_empty());
    answer(&mut session, "  ");
    let error = session.app.status.error.clone().unwrap();
    assert!(error.contains("place name"), "{error}");
    // Two numbers with one comma are coordinates, so a value out of range is no search.
    type_text(&mut session, "ob");
    answer(&mut session, "95, 12");
    let error = session.app.status.error.clone().unwrap();
    assert!(error.contains("latitude"), "{error}");
    assert_eq!(session.app.place_search, None);
    type_text(&mut session, "ob");
    answer(&mut session, "51.3396, 12.3713");
    assert_eq!(
        opened(),
        ["https://brouter.de/brouter-web/#map=12/51.339600/12.371300/standard&profile=trekking"]
    );
}

#[tokio::test]
async fn o_b_without_a_track_searches_a_place_name_and_opens_the_picked_hit() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _ridge, mut messages) = listening_on_ridge(&dir);
    let server = Server::start(vec![("/v1/search", Reply::ok(LEIPZIG))]).await;
    session.place_site = server.base().to_owned();
    type_text(&mut session, "a");
    answer(&mut session, "Coast");
    type_text(&mut session, "ob");
    answer(&mut session, "Leipzig");
    assert_eq!(session.app.place_search.as_deref(), Some("Leipzig"));
    assert!(session.app.status.text.contains("searching"));
    until_places(&mut session, &mut messages).await;
    assert!(server.requests()[0].contains("name=Leipzig"));
    assert_eq!(session.app.mode(), Mode::Pick);
    assert!(session.takes_letters());
    let picker = session.app.place_picker().unwrap();
    let choices = crate::tui::routes::app::App::place_choices(picker);
    assert_eq!(choices.len(), 8);
    assert_eq!(choices[0].label, "Leipzig, Saxony, Germany");
    // The letters go into the filter of the picker: one hit in Saskatchewan stays.
    type_text(&mut session, "saskatchewan");
    let picker = session.app.place_picker().unwrap();
    assert_eq!(crate::tui::routes::app::App::place_choices(picker).len(), 1);
    session.on_event(&key(KeyCode::Enter));
    assert_eq!(session.app.overlay, None);
    assert_eq!(
        opened(),
        [
            "https://brouter.de/brouter-web/#map=12/52.183390/-108.684050/standard&profile=hiking-mountain"
        ]
    );
    // Esc closes the picker of a second search and opens nothing.
    type_text(&mut session, "ob");
    answer(&mut session, "Leipzig");
    until_places(&mut session, &mut messages).await;
    session.on_event(&key(KeyCode::Down));
    assert_eq!(session.app.place_picker().unwrap().cursor, 1);
    session.on_event(&key(KeyCode::Esc));
    assert_eq!(session.app.overlay, None);
    assert!(opened().is_empty());
}

#[tokio::test]
async fn a_place_search_without_a_hit_or_with_an_error_shows_a_message() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _ridge, mut messages) = listening_on_ridge(&dir);
    let server = Server::start(vec![
        ("/v1/search?name=Nowhere", Reply::ok("{}")),
        ("/v1/search", Reply::status(500)),
    ])
    .await;
    session.place_site = server.base().to_owned();
    type_text(&mut session, "a");
    answer(&mut session, "Coast");
    type_text(&mut session, "ob");
    answer(&mut session, "Nowhere");
    until_places(&mut session, &mut messages).await;
    assert_eq!(session.app.overlay, None);
    assert_eq!(session.app.status.text, "No place matches \"Nowhere\".");
    type_text(&mut session, "ob");
    answer(&mut session, "Leipzig");
    until_places(&mut session, &mut messages).await;
    let error = session.app.status.error.clone().unwrap();
    assert!(error.starts_with("The place search failed"), "{error}");
}

#[test]
fn an_old_answer_of_the_place_search_changes_nothing_and_a_dialog_keeps_its_place() {
    let mut app = crate::tui::routes::app::tests::app();
    let hits = || crate::geo::search::Hit {
        name: "Leipzig".to_owned(),
        region: None,
        country: None,
        country_code: None,
        latitude: 51.34,
        longitude: 12.37,
        timezone: None,
    };
    assert!(!app.places_found("Leipzig", Ok(vec![hits()])));
    app.search_place("Leipzig".to_owned());
    assert!(!app.places_found("Halle", Ok(vec![hits()])));
    app.overlay = Some(Overlay::Help);
    assert!(app.places_found("Leipzig", Ok(vec![hits()])));
    assert_eq!(app.overlay, Some(Overlay::Help));
    assert!(app.status.text.contains("ob searches again"));
}

#[tokio::test]
async fn o_capital_a_changes_the_stored_page_and_the_empty_text_removes_it() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, ridge) = on_ridge(&dir);
    let old = "https://www.outdooractive.com/en/route/hiking/ridge/1234/";
    let new = "https://www.outdooractive.com/en/route/hiking/ridge/5678/";
    // Without a page, the prompt starts empty.
    type_text(&mut session, "oA");
    assert_eq!(session.app.mode(), Mode::Edit);
    assert!(prompt_text(&session).is_empty());
    answer(&mut session, old);
    assert_eq!(
        stored(&session, ridge)
            .unwrap()
            .outdooractive_url
            .as_deref(),
        Some(old)
    );
    assert!(opened().is_empty(), "oA opens nothing");
    // The prompt shows the stored page, and a bad page is an error that changes nothing.
    type_text(&mut session, "oA");
    assert_eq!(prompt_text(&session), old);
    session.on_event(&key(KeyCode::Esc));
    type_text(&mut session, "oA");
    clear_prompt(&mut session);
    answer(&mut session, "https://example.org/tour");
    let error = session.app.status.error.clone().unwrap();
    assert!(error.contains("outdooractive.com"), "{error}");
    type_text(&mut session, "oA");
    clear_prompt(&mut session);
    answer(&mut session, new);
    let adventure = stored(&session, ridge).unwrap();
    assert_eq!(adventure.outdooractive_url.as_deref(), Some(new));
    assert_eq!(session.app.status.text, "outdooractive link saved");
    // The link of the old page stays, and the new page adds its own link.
    let urls: Vec<&str> = adventure
        .links
        .iter()
        .map(|link| link.url.as_str())
        .collect();
    assert_eq!(urls, [old, new]);
    type_text(&mut session, "oA");
    clear_prompt(&mut session);
    answer(&mut session, "");
    let adventure = stored(&session, ridge).unwrap();
    assert_eq!(adventure.outdooractive_url, None);
    assert_eq!(adventure.links.len(), 2);
    assert_eq!(session.app.status.text, "outdooractive link removed");
    // Without a page, `oa` asks for one again.
    type_text(&mut session, "oa");
    assert_eq!(session.app.mode(), Mode::Edit);
}
