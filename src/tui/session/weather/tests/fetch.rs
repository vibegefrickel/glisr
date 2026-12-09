//! The fetch of all places, its cache files and its messages.

use super::*;
use crate::http::server::{Reply, Server};

#[tokio::test]
async fn the_fetch_sends_the_forecasts_and_writes_the_cache() {
    let server = Server::start(vec![("/v1/forecast", Reply::ok(ONE_PLACE))]).await;
    let dir = tempfile::tempdir().unwrap();
    let place = fixture_place();
    let (mut session, mut messages) = wired(dir.path(), vec![place.clone()]);
    session.site = server.base().to_owned();
    session.start_fetch();
    session.start_fetch();
    let message = next(&mut messages).await;
    let Msg::ForecastsFetched(Ok(fetched)) = &message else {
        panic!("{message:?}");
    };
    assert_eq!(fetched.forecasts.len(), 1);
    assert!(fetched.dropped.is_empty());
    assert_eq!(server.requests().len(), 1, "one fetch at a time");
    let cached = cache::read(&session.paths, &place.id()).unwrap().unwrap();
    assert_eq!(cached, fetched.forecasts[0].1);
    assert!(session.on_message(message));
    assert_eq!(session.app.forecast(&place), Some(&cached));
}

#[tokio::test]
async fn a_failed_fetch_shows_the_error() {
    let server = Server::start(vec![("/v1/forecast", Reply::status(500))]).await;
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages) = wired(dir.path(), vec![fixture_place()]);
    session.site = server.base().to_owned();
    session.start_fetch();
    let message = next(&mut messages).await;
    assert!(
        matches!(message, Msg::ForecastsFetched(Err(_))),
        "{message:?}"
    );
    assert!(session.on_message(message));
    let error = session.app.status.error.clone().unwrap();
    assert!(error.starts_with("Open-Meteo did not answer: "), "{error}");
}

#[tokio::test]
async fn a_dropped_place_shows_in_the_message_row_until_the_next_good_fetch() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = wired(dir.path(), vec![fixture_place()]);
    let dropped = |place: &Place| Dropped {
        id: place.id(),
        place: place.short_name(),
        reason: "no value".to_owned(),
    };
    let leipzig = fixture_place();
    let lisboa = place("Lisboa", None, 38.72, -9.14);
    let one = Fetched {
        forecasts: Vec::new(),
        dropped: vec![dropped(&leipzig)],
    };
    assert!(session.on_message(Msg::ForecastsFetched(Ok(one))));
    // The place has no old forecast, so the message says that nothing stays.
    assert_eq!(
        session.app.status.error.as_deref(),
        Some("No forecast for Leipzig: no value.")
    );
    let two = Fetched {
        forecasts: Vec::new(),
        dropped: vec![dropped(&leipzig), dropped(&lisboa)],
    };
    session.on_message(Msg::ForecastsFetched(Ok(two)));
    let text = session.app.status.error.clone().unwrap();
    assert!(text.starts_with("No forecast for 2 places: "), "{text}");
    session.on_message(Msg::ForecastsFetched(Ok(Fetched::default())));
    assert_eq!(session.app.status.error, None);
}

#[tokio::test]
async fn a_dropped_place_keeps_its_old_forecast() {
    let dir = tempfile::tempdir().unwrap();
    let place = fixture_place();
    let (mut session, _messages) = wired(dir.path(), vec![place.clone()]);
    let old = crate::tui::weather::app::tests::forecast(2);
    session.app.merge_forecasts(vec![(place.id(), old.clone())]);
    let fetched = Fetched {
        forecasts: Vec::new(),
        dropped: vec![Dropped {
            id: place.id(),
            place: "Leipzig".to_owned(),
            reason: "no value".to_owned(),
        }],
    };
    session.on_message(Msg::ForecastsFetched(Ok(fetched)));
    assert_eq!(session.app.forecast(&place), Some(&old));
    let text = session.app.status.error.clone().unwrap();
    assert!(text.ends_with("The forecast stays as it was."), "{text}");
}

#[tokio::test]
async fn a_dropped_place_does_not_borrow_the_forecast_of_a_namesake() {
    let dir = tempfile::tempdir().unwrap();
    let first = place("Neustadt", None, 51.0, 12.0);
    let second = place("Neustadt", None, 48.0, 11.0);
    let (mut session, _messages) = wired(dir.path(), vec![first.clone(), second.clone()]);
    session.app.merge_forecasts(vec![(
        first.id(),
        crate::tui::weather::app::tests::forecast(2),
    )]);
    let fetched = Fetched {
        forecasts: Vec::new(),
        dropped: vec![Dropped {
            id: second.id(),
            place: second.short_name(),
            reason: "no value".to_owned(),
        }],
    };
    session.on_message(Msg::ForecastsFetched(Ok(fetched)));
    let text = session.app.status.error.clone().unwrap();
    assert!(text.starts_with("No forecast for Neustadt"), "{text}");
}

#[tokio::test]
async fn a_failed_cache_write_keeps_the_forecasts() {
    let server = Server::start(vec![("/v1/forecast", Reply::ok(ONE_PLACE))]).await;
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages) = wired(dir.path(), vec![fixture_place()]);
    // A file where the cache directory belongs makes every write fail.
    std::fs::create_dir_all(&session.paths.cache_dir).unwrap();
    std::fs::write(session.paths.forecast_dir(), "").unwrap();
    session.site = server.base().to_owned();
    session.start_fetch();
    let message = next(&mut messages).await;
    assert!(
        matches!(message, Msg::ForecastsFetched(Ok(_))),
        "{message:?}"
    );
}

#[tokio::test]
async fn without_places_nothing_is_fetched() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = wired(dir.path(), Vec::new());
    session.start_fetch();
    assert!(session.fetch.is_none());
}

#[tokio::test]
async fn a_fetch_after_the_end_of_the_loop_goes_nowhere() {
    let server = Server::start(vec![("/v1/forecast", Reply::ok(ONE_PLACE))]).await;
    let dir = tempfile::tempdir().unwrap();
    let (mut session, messages) = wired(dir.path(), vec![fixture_place()]);
    drop(messages);
    session.site = server.base().to_owned();
    session.start_fetch();
    session.fetch.take().unwrap().await.unwrap();
}

/// A session on a test server that answers every request with the forecast of `ONE_PLACE`.
async fn on_server(dir: &Path) -> (Session, mpsc::UnboundedReceiver<Msg>, Server) {
    let server = Server::start(vec![("/v1/forecast", Reply::ok(ONE_PLACE))]).await;
    let (mut session, messages) = wired(dir, vec![fixture_place()]);
    session.site = server.base().to_owned();
    (session, messages, server)
}

/// Takes the two messages of a fetch of all places and gives them to the session.
async fn finish_fetch(session: &mut Session, messages: &mut mpsc::UnboundedReceiver<Msg>) {
    let fetched = next(messages).await;
    session.on_message(fetched);
    let ended = next(messages).await;
    assert!(matches!(ended, Msg::FetchEnded(_)), "{ended:?}");
    session.on_message(ended);
}

#[tokio::test]
async fn r_fetches_all_places_and_a_running_fetch_blocks_it() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages, server) = on_server(dir.path()).await;
    assert!(!session.on_event(&key(KeyCode::Char('r'))));
    assert!(session.app.fetching);
    session.on_event(&key(KeyCode::Char('r')));
    finish_fetch(&mut session, &mut messages).await;
    assert!(!session.app.fetching);
    assert!(session.fetch.is_none());
    assert_eq!(server.requests().len(), 1, "the second r found a fetch");
    session.on_event(&key(KeyCode::Char('r')));
    finish_fetch(&mut session, &mut messages).await;
    assert_eq!(server.requests().len(), 2, "r fetches again after the end");
}

#[tokio::test]
async fn the_end_of_an_older_fetch_keeps_the_newer_fetch_running() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages, server) = on_server(dir.path()).await;
    session.start_fetch();
    // The task ended, but the loop has not read its `FetchEnded` yet. `r` starts a second fetch.
    session.fetch.as_mut().unwrap().await.unwrap();
    session.start_fetch();
    assert_eq!(session.fetches, 2);
    finish_fetch(&mut session, &mut messages).await;
    assert!(session.app.fetching, "the end of fetch 1 ended fetch 2");
    finish_fetch(&mut session, &mut messages).await;
    assert!(!session.app.fetching);
    assert!(session.fetch.is_none());
    assert_eq!(server.requests().len(), 2);
}

#[tokio::test]
async fn the_focus_does_not_fetch() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages, server) = on_server(dir.path()).await;
    assert!(!session.on_event(&Event::FocusGained));
    assert!(session.fetch.is_none());
    assert!(server.requests().is_empty());
}

#[tokio::test]
async fn the_error_row_names_the_time_of_the_cache() {
    let server = Server::start(vec![("/v1/forecast", Reply::status(500))]).await;
    let dir = tempfile::tempdir().unwrap();
    let place = fixture_place();
    let cached = crate::tui::weather::app::tests::forecast(2);
    cache::write(&Paths::below(dir.path()), &place.id(), &cached).unwrap();
    let (mut session, mut messages) = wired(dir.path(), vec![place]);
    session.site = server.base().to_owned();
    session.start_fetch();
    let message = next(&mut messages).await;
    session.on_message(message);
    let time = crate::tui::weather::format::clock(cached.fetched_at, &jiff::tz::TimeZone::system());
    let error = session.app.status.error.clone().unwrap();
    assert!(error.starts_with("Open-Meteo did not answer: "), "{error}");
    // The cache of the fixture is from another day, so the text names its day before the time.
    assert!(error.contains(". The forecast is from "), "{error}");
    assert!(error.ends_with(&format!(" {time}.")), "{error}");
}

#[tokio::test]
async fn the_error_row_without_a_cache_has_no_time() {
    let server = Server::start(vec![("/v1/forecast", Reply::status(500))]).await;
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages) = wired(dir.path(), vec![fixture_place()]);
    session.site = server.base().to_owned();
    session.start_fetch();
    let message = next(&mut messages).await;
    session.on_message(message);
    let error = session.app.status.error.clone().unwrap();
    assert!(error.ends_with('.'), "{error}");
    assert!(!error.contains("The forecast is from"), "{error}");
}

#[tokio::test]
async fn the_next_good_fetch_clears_the_fetch_error_only() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = wired(dir.path(), vec![fixture_place()]);
    session.on_message(Msg::ForecastsFetched(Err("timeout".to_owned())));
    assert!(session.app.status.error.is_some());
    session.on_message(Msg::ForecastsFetched(Ok(Fetched::default())));
    assert_eq!(session.app.status.error, None);
    // Another error stays: the good fetch did not set it.
    session.on_message(Msg::ForecastsFetched(Err("timeout".to_owned())));
    session.app.status.error = Some("the file is read-only".to_owned());
    session.on_message(Msg::ForecastsFetched(Ok(Fetched::default())));
    assert_eq!(
        session.app.status.error.as_deref(),
        Some("the file is read-only")
    );
}
