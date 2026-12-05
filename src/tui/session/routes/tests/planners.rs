//! The planners: `oa` and `oA` for Outdooractive and `ob` for brouter-web. No test opens a
//! browser, and the place search of `ob` asks the test server.

use std::time::Duration;

use tokio::sync::mpsc;

use super::{
    edits::{answer, clear_prompt, prompt_text, stored, type_text},
    key, listening_on_ridge, on_ridge, opened,
};
use crate::{
    http::server::{Reply, Server},
    model::TrackKind,
    msg::Msg,
    tracks::brouter,
    tui::{
        routes::app::{Mode, Overlay},
        session::routes::{KeyCode, Session},
    },
};

/// The answer of the place search of Open-Meteo for "Leipzig", with eight hits.
const LEIPZIG: &str = include_str!("../../../../geo/fixtures/search_leipzig.json");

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

#[tokio::test]
async fn o_a_asks_for_the_page_checks_it_stores_it_and_opens_it() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, ridge) = on_ridge(&dir);
    type_text(&mut session, "oa");
    assert_eq!(session.app.mode(), Mode::Edit);
    answer(&mut session, "https://example.org/tour");
    let error = session.app.status.error.clone().unwrap();
    assert!(error.contains("outdooractive.com"), "{error}");
    assert_eq!(prompt_text(&session), "https://example.org/tour");
    clear_prompt(&mut session);
    answer(&mut session, "ftp://www.outdooractive.com/x");
    assert!(session.app.status.error.is_some());
    assert_eq!(stored(&session, ridge).unwrap().outdooractive_url, None);
    let url = "https://www.outdooractive.com/en/route/hiking/ridge/1234/";
    clear_prompt(&mut session);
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
    type_text(&mut session, "xp");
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
    clear_prompt(&mut session);
    answer(&mut session, "95, 12");
    let error = session.app.status.error.clone().unwrap();
    assert!(error.contains("latitude"), "{error}");
    assert_eq!(session.app.place_search, None);
    clear_prompt(&mut session);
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
    // A `g` while the search runs drops when the picker opens, so the next `k` moves.
    type_text(&mut session, "ob");
    answer(&mut session, "Leipzig");
    type_text(&mut session, "g");
    assert_eq!(session.app.keys.pending(), Some("g"));
    until_places(&mut session, &mut messages).await;
    assert_eq!(session.app.keys.pending(), None);
    session.on_event(&key(KeyCode::Esc));
    let cursor = session.app.cursor;
    type_text(&mut session, "k");
    assert_eq!(session.app.cursor + 1, cursor);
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
