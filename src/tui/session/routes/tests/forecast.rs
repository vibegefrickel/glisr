//! The forecast of the selected adventure: the fetch only for dates in range and a track, one
//! fetch at a time, no second fetch within 1 hour, the drop of a stale result and the error.

use jiff::ToSpan;

use super::*;
use crate::{
    http::server::{Reply, Server},
    tui::routes::app::ForecastState,
};

const LEIPZIG: &str = include_str!("../../../../meteo/fixtures/leipzig.json");

/// Gives the selected adventure the days from today + `offset` to today + `offset` + `length`.
fn date_selected(session: &mut Session, offset: i64, length: i64) -> AdventureId {
    let id = session.app.selected().unwrap().id;
    let start = session.app.today().saturating_add(offset.days());
    let adventure = session
        .app
        .adventures
        .iter_mut()
        .find(|adventure| adventure.id == id)
        .unwrap();
    adventure.start_date = Some(start);
    adventure.end_date = Some(start.saturating_add(length.days()));
    id
}

/// Hands the messages of the tasks to the session until a forecast arrives, and gives its
/// adventure.
async fn next_forecast(
    session: &mut Session,
    messages: &mut mpsc::UnboundedReceiver<Msg>,
) -> AdventureId {
    loop {
        let message = tokio::time::timeout(Duration::from_secs(20), messages.recv())
            .await
            .unwrap()
            .unwrap();
        let forecast = match &message {
            Msg::RouteForecastFetched { id, .. } => Some(*id),
            _ => None,
        };
        session.on_message(message);
        if let Some(id) = forecast {
            return id;
        }
    }
}

/// The session with its forecast site at a server that answers `reply`.
async fn served(
    dir: &tempfile::TempDir,
    reply: Reply,
) -> (Session, mpsc::UnboundedReceiver<Msg>, Server) {
    let server = Server::start(vec![("/v1/forecast", reply)]).await;
    let (mut session, messages) = session(dir);
    session.forecast_site = Some(server.base().to_owned());
    (session, messages, server)
}

#[tokio::test]
async fn only_an_adventure_with_dates_in_range_and_a_track_fetches() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages, server) = served(&dir, Reply::ok(LEIPZIG)).await;
    let id = session.app.selected().unwrap().id;
    session.follow_selection();
    assert_eq!(session.app.forecast(id), ForecastState::NoDates);
    date_selected(&mut session, 17, 2);
    session.follow_selection();
    assert_eq!(session.app.forecast(id), ForecastState::OutOfRange);
    date_selected(&mut session, -96, 2);
    session.follow_selection();
    assert_eq!(session.app.forecast(id), ForecastState::OutOfRange);
    assert_eq!(session.app.forecasts.loading, None);
    date_selected(&mut session, -2, 2);
    session.follow_selection();
    assert_eq!(session.app.forecasts.loading, Some(id));
    assert_eq!(session.app.forecast(id), ForecastState::Loading);
    assert_eq!(next_forecast(&mut session, &mut messages).await, id);
    assert!(matches!(session.app.forecast(id), ForecastState::Days(_)));
    assert_eq!(session.app.forecasts.loading, None);
    let request = &server.requests()[0];
    assert!(request.contains("forecast_days=16"), "{request}");
    // The result is fresh, so the next follow asks nothing.
    session.follow_selection();
    assert_eq!(session.app.forecasts.loading, None);
    assert_eq!(server.requests().len(), 1);
}

#[tokio::test]
async fn an_adventure_without_a_track_does_not_fetch() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages, server) = served(&dir, Reply::ok(LEIPZIG)).await;
    let id = date_selected(&mut session, 0, 0);
    let adventure = session
        .app
        .adventures
        .iter_mut()
        .find(|adventure| adventure.id == id)
        .unwrap();
    adventure.tracks.clear();
    session.follow_selection();
    assert_eq!(session.app.forecasts.loading, None);
    assert_eq!(session.app.forecast(id), ForecastState::NoTrack);
    assert!(server.requests().is_empty());
}

#[tokio::test]
async fn one_fetch_runs_at_a_time() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages, server) = served(&dir, Reply::ok(LEIPZIG)).await;
    let first = date_selected(&mut session, 0, 1);
    session.follow_selection();
    type_text(&mut session, "j");
    let second = date_selected(&mut session, 3, 0);
    session.follow_selection();
    assert_ne!(first, second);
    assert_eq!(session.app.forecasts.loading, Some(first));
    assert_eq!(session.app.forecast(second), ForecastState::Loading);
    // The end of the first fetch starts the fetch of the selected adventure.
    assert_eq!(next_forecast(&mut session, &mut messages).await, first);
    assert_eq!(session.app.forecasts.loading, Some(second));
    assert_eq!(next_forecast(&mut session, &mut messages).await, second);
    assert_eq!(server.requests().len(), 2);
}

#[tokio::test]
async fn the_result_of_an_adventure_with_other_dates_drops() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages, server) = served(&dir, Reply::ok(LEIPZIG)).await;
    let id = date_selected(&mut session, 0, 1);
    session.follow_selection();
    date_selected(&mut session, 1, 1);
    assert_eq!(next_forecast(&mut session, &mut messages).await, id);
    // The old result dropped, so the new dates ask again.
    assert_eq!(session.app.forecasts.loading, Some(id));
    assert_eq!(session.app.forecast(id), ForecastState::Loading);
    assert_eq!(next_forecast(&mut session, &mut messages).await, id);
    assert!(matches!(session.app.forecast(id), ForecastState::Days(_)));
    assert_eq!(server.requests().len(), 2);
}

#[tokio::test]
async fn a_failed_fetch_shows_its_error() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages, _server) = served(&dir, Reply::status(500)).await;
    let id = date_selected(&mut session, 0, 0);
    session.follow_selection();
    next_forecast(&mut session, &mut messages).await;
    let ForecastState::Failed(error) = session.app.forecast(id) else {
        panic!("no error: {:?}", session.app.forecast(id));
    };
    assert!(error.contains("500"), "{error}");
}

#[tokio::test]
async fn without_a_site_nothing_fetches() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages) = session(&dir);
    let id = date_selected(&mut session, 0, 0);
    session.follow_selection();
    assert_eq!(session.app.forecasts.loading, None);
    assert_eq!(session.app.forecast(id), ForecastState::Loading);
}
