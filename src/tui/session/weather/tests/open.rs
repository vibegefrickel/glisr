//! `gw` of the Routes tab: a new start point goes to the store and gets its forecast from the
//! test server, and a known one only takes the cursor.

use super::{ONE_PLACE, fixture_place, next, wired};
use crate::{
    http::server::{Reply, Server},
    model::Place,
    msg::Msg,
};

#[tokio::test]
async fn a_new_start_point_goes_to_the_store_and_gets_its_forecast() {
    let dir = tempfile::tempdir().unwrap();
    let server = Server::start(vec![("/v1/forecast", Reply::ok(ONE_PLACE))]).await;
    let (mut session, mut messages) = wired(dir.path(), Vec::new());
    session.site = server.base().to_owned();
    let start = fixture_place();
    session.open_place(&start, None);
    assert_eq!(session.app.selected_place(), Some(&start));
    assert_eq!(
        session.store.places().unwrap(),
        std::slice::from_ref(&start)
    );
    let fetched = next(&mut messages).await;
    assert!(
        matches!(fetched, Msg::ForecastsFetched(Ok(_))),
        "{fetched:?}"
    );
    session.on_message(fetched);
    assert!(session.app.forecasts.contains_key(&start.id()));
    assert_eq!(server.requests().len(), 1);
}

#[tokio::test]
async fn a_known_start_point_only_takes_the_cursor() {
    let dir = tempfile::tempdir().unwrap();
    let other = Place::at(48.0, 9.0);
    let (mut session, mut messages) = wired(dir.path(), vec![other, fixture_place()]);
    session.open_place(&Place::at(51.340_02, 12.369_98), None);
    assert_eq!(session.app.selected_place(), Some(&fixture_place()));
    assert_eq!(session.app.places.len(), 2);
    assert!(session.store.places().unwrap().is_empty(), "no write");
    messages.try_recv().unwrap_err();
}
