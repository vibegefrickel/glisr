//! The link between a transport and an adventure: `gt`, the dates, the way back and the link keys.

use super::*;

/// The answer of the stop search opens the picker, and Enter takes the nearest stop. The search
/// takes the keys again.
async fn take_nearest_stop(session: &mut Session, messages: &mut mpsc::UnboundedReceiver<Msg>) {
    assert!(settle(session, messages).await);
    assert_eq!(session.app.mode(), Mode::Pick);
    session.on_event(&key(KeyCode::Enter));
    assert_eq!(session.app.mode(), Mode::Edit);
}

#[tokio::test]
async fn gt_fills_the_search_of_the_way_there_and_then_of_the_way_back_of_one_transport() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages, id) = session(&dir);
    let server = serve(&mut session, ONE_HIT).await;
    session.open_adventure(id);
    assert!(session.app.form.line.text().ends_with(" 18.5. at 7"));
    // The stops near the start of the track open the picker, the nearest first.
    take_nearest_stop(&mut session, &mut messages).await;
    assert!(
        server.requests()[0].contains("place=50.9%2C10.3&type=STOP"),
        "{:?}",
        server.requests()
    );
    assert_eq!(session.app.form.line.text(), "Ridge Foot 18.5. at 7");
    session.on_event(&key(KeyCode::Enter));
    assert!(settle(&mut session, &mut messages).await);
    assert!(server.requests()[1].contains("toPlace=50.901%2C10.301"));
    press(&mut session, "a");
    assert_eq!(stored(&session), [(1, Some(id), false)]);
    // The way back starts where the way there ends and arrives home by 18:00 on the last day.
    assert_eq!(session.app.form.from.text(), "Ridge Foot");
    assert_eq!(session.app.form.line.text(), "Ashford 20.5. by 18");
    session.on_event(&key(KeyCode::Up));
    assert_eq!(session.app.form.line.text(), "Ashford 21.5. by 18");
    session.on_event(&key(KeyCode::Down));
    // Esc and a later gt fill the same search of the way back.
    session.on_event(&key(KeyCode::Esc));
    session.app.form = crate::tui::transport::app::SearchForm::default();
    session.open_adventure(id);
    assert_eq!(session.app.form.line.text(), "Ashford 20.5. by 18");
    session.on_event(&key(KeyCode::Enter));
    assert!(settle(&mut session, &mut messages).await);
    // Each search asks the first page, then the page before and the page after.
    let requests = server.requests();
    assert_eq!(requests.len(), 7, "{requests:?}");
    assert!(requests[2].ends_with("&pageCursor=EARLIER%7C1779080000"));
    assert!(requests[3].ends_with("&pageCursor=LATER%7C1779080000"));
    assert!(
        requests[4].contains("fromPlace=50.6%2C10.9&toPlace=51.2%2C12.1"),
        "{requests:?}"
    );
    assert!(
        requests[4].contains("time=2026-05-20T18%3A00%3A00Z&arriveBy=true"),
        "{requests:?}"
    );
    press(&mut session, "a");
    assert_eq!(stored(&session), [(1, Some(id), true)]);
    assert_eq!(session.app.status.text, "saved the way back of \"Ridge\"");
    // The way back of the plan leaves on 18 May, so the adventure ends then.
    let adventure = session.store.adventures().unwrap().remove(0);
    assert_eq!(adventure.end_date, Some(jiff::civil::date(2026, 5, 18)));
    // With both ways, gt selects the transport, and g r opens the adventure in Routes.
    session.open_adventure(id);
    assert_eq!(session.app.selected_transport().unwrap().id.0, 1);
    press(&mut session, "gr");
    assert_eq!(session.take_navigation(), Some(Navigate::Routes(id)));
    assert_eq!(session.take_navigation(), None);
}

#[tokio::test]
async fn the_outbound_trip_dates_an_adventure_without_dates_as_an_overnighter() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages, id) = session(&dir);
    let _server = serve(&mut session, ONE_HIT).await;
    session.store.set_dates(id, None).unwrap();
    let adventures = session.store.adventures().unwrap();
    session.share(&adventures, &[home()], &[]);
    session.open_adventure(id);
    assert!(session.app.form.line.text().ends_with(" at 7"));
    take_nearest_stop(&mut session, &mut messages).await;
    let stop = session.app.read_line().unwrap().0.rest;
    type_text(&mut session, &format!("{stop} 18.5. at 7"));
    session.on_event(&key(KeyCode::Enter));
    assert!(settle(&mut session, &mut messages).await);
    press(&mut session, "a");
    let adventure = session.store.adventures().unwrap().remove(0);
    assert_eq!(
        (adventure.start_date, adventure.end_date),
        (
            Some(jiff::civil::date(2026, 5, 18)),
            Some(jiff::civil::date(2026, 5, 19))
        )
    );
    assert_eq!(session.app.form.line.text(), "Ashford 19.5. by 18");
}

#[tokio::test]
async fn the_way_back_keeps_the_parts_of_a_trip_in_parts() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages, id) = session(&dir);
    let _server = serve(&mut session, ONE_HIT).await;
    let day = |year, month, day| jiff::civil::date(year, month, day);
    // Days after today: Transitous answers no search before today.
    let parts = [
        (day(2099, 5, 2), day(2099, 5, 3)),
        (day(2099, 5, 16), day(2099, 5, 17)),
    ];
    session.store.set_ranges(id, &parts).unwrap();
    let adventures = session.store.adventures().unwrap();
    session.share(&adventures, &[home()], &[]);
    session.open_adventure(id);
    take_nearest_stop(&mut session, &mut messages).await;
    session.on_event(&key(KeyCode::Enter));
    assert!(settle(&mut session, &mut messages).await);
    press(&mut session, "a");
    // The save of the way there fills the search of the way back.
    session.on_event(&key(KeyCode::Enter));
    assert!(settle(&mut session, &mut messages).await);
    press(&mut session, "a");
    assert!(session.store.transports().unwrap()[0].back.is_some());
    let adventure = session.store.adventures().unwrap().remove(0);
    assert_eq!(adventure.parts, parts.to_vec());
    assert_eq!(adventure.end_date, Some(day(2099, 5, 17)));
}

#[tokio::test]
async fn a_failed_stop_search_keeps_the_point_of_the_track() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages, id) = session(&dir);
    let server = Server::start(vec![("/api/v1/reverse-geocode", Reply::status(500))]).await;
    session.site = server.base().to_owned();
    session.open_adventure(id);
    assert!(settle(&mut session, &mut messages).await);
    let error = session.app.status.error.clone().unwrap();
    assert!(error.contains("the stop search failed"), "{error}");
    assert_eq!(session.app.mode(), Mode::Edit);
    assert!(session.app.form.line.text().starts_with("Fernhill "));
    assert_eq!(session.app.way(), Some(Way::There(id)));
}

#[tokio::test]
async fn a_links_a_saved_transport_and_an_adventure_with_a_transport_asks_first() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut messages, id) = session(&dir);
    let _server = serve(&mut session, ONE_HIT).await;
    search(&mut session, "50.25, 11.5 18.5.2026 at 7");
    assert!(settle(&mut session, &mut messages).await);
    press(&mut session, "ajah");
    assert_eq!(stored(&session), [(1, None, false), (2, None, false)]);
    press(&mut session, "j");
    session.on_event(&key(KeyCode::Char('A')));
    assert_eq!(session.app.mode(), Mode::Pick);
    session.on_event(&key(KeyCode::Enter));
    assert_eq!(session.app.status.text, "linked the transport to \"Ridge\"");
    assert_eq!(stored(&session), [(1, Some(id), false), (2, None, false)]);
    press(&mut session, "j");
    session.on_event(&key(KeyCode::Char('A')));
    session.on_event(&key(KeyCode::Enter));
    assert_eq!(session.app.mode(), Mode::Confirm);
    press(&mut session, "y");
    assert_eq!(stored(&session), [(1, None, false), (2, Some(id), false)]);
    session.on_event(&key(KeyCode::Char('A')));
    assert_eq!(
        session.app.status.text,
        "unlinked the transport from \"Ridge\""
    );
    assert_eq!(stored(&session), [(1, None, false), (2, None, false)]);
    press(&mut session, "xy");
    assert_eq!(session.app.status.text, "removed the transport");
    assert_eq!(stored(&session), [(1, None, false)]);
}

#[tokio::test]
async fn the_shared_adventures_keep_no_pois_and_no_areas() {
    use crate::model::{AreaClass, AreaSection, AreaSource, Coordinate, Poi, PoiCategory};
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _messages, _id) = session(&dir);
    let mut adventures = session.store.adventures().unwrap();
    let track = &mut adventures[0].tracks[0];
    track.pois.push(Poi {
        osm_id: "node/1".to_owned(),
        category: PoiCategory::DrinkingWater,
        name: None,
        at: Coordinate {
            latitude: 50.9,
            longitude: 10.3,
        },
        at_m: 100,
        off_m: 10,
        opening_hours: None,
        tags: std::collections::BTreeMap::new(),
    });
    track.areas.push(AreaSection {
        source: AreaSource::Bfn,
        class: AreaClass::NatureReserve,
        name: "Invented Moor".to_owned(),
        area_id: "1".to_owned(),
        from_m: 0,
        to_m: 50,
    });
    session.share(&adventures, &[home()], &[]);
    let kept = &session.app.adventures[0].tracks[0];
    assert!(kept.pois.is_empty() && kept.areas.is_empty());
    assert_eq!(kept.stats, adventures[0].tracks[0].stats);
}
