//! The marked routes of Waymarked Trails on the picture of the map: `zt`, the kinds of the
//! activity, the cache and a server that fails.

use super::*;
use crate::{map::layer::Routes, model::Activity};

/// The requests of `server` below the layer `path` of Waymarked Trails.
fn asked(server: &Server, path: &str) -> usize {
    let prefix = format!("/waymarked/{path}/");
    server
        .requests()
        .iter()
        .filter(|request| request.starts_with(&prefix))
        .count()
}

#[tokio::test]
async fn a_hike_shows_the_hiking_routes_only_after_zt() {
    let dir = tempfile::tempdir().unwrap();
    let server = Server::start(vec![
        ("/osm/", Reply::ok(tile())),
        ("/waymarked/", Reply::ok(tile())),
    ])
    .await;
    let (mut session, mut messages) = on_ridge(&dir, &server).await;
    assert_eq!(session.app.selected().unwrap().activity, Activity::Hike);
    let mut pictures = PictureCache::new(Start::for_kitty(CELL), true);
    draw_and_load(&mut session, &mut pictures);
    let (spec, _) = map_result(&mut session, &mut messages, &mut pictures).await;
    assert!(spec.routes.is_empty());
    assert_eq!(asked(&server, "hiking"), 0);
    session.on_event(&key(KeyCode::Char('z')));
    session.on_event(&key(KeyCode::Char('t')));
    assert!(session.app.trails);
    draw_and_load(&mut session, &mut pictures);
    let (spec, size) = map_result(&mut session, &mut messages, &mut pictures).await;
    size.unwrap();
    assert_eq!(spec.routes, [Routes::Hiking]);
    assert_eq!(asked(&server, "hiking"), spec.frame.tiles().len());
    assert_eq!(asked(&server, "cycling") + asked(&server, "mtb"), 0);
    assert!(dir.path().join("tiles/waymarked-hiking").is_dir());
    // Only the requests of the marked routes carry the Referer that their terms ask for.
    let referer = format!(
        "referer: {}",
        crate::map::layer::WAYMARKED_REFERER.to_lowercase()
    );
    let heads = server.heads();
    assert!(
        heads
            .iter()
            .filter(|head| head.contains("/waymarked/"))
            .all(|head| head.contains(&referer))
    );
    assert!(
        heads
            .iter()
            .filter(|head| head.contains("/osm/"))
            .all(|head| !head.contains("referer:"))
    );
}

#[tokio::test]
async fn a_bike_trip_asks_the_cycling_and_the_mtb_routes_and_a_failing_layer_stops() {
    let dir = tempfile::tempdir().unwrap();
    // Only the cycling routes answer.
    let server = Server::start(vec![
        ("/osm/", Reply::ok(tile())),
        ("/waymarked/cycling/", Reply::ok(tile())),
    ])
    .await;
    let (mut session, mut messages) = on_ridge(&dir, &server).await;
    session.on_event(&key(KeyCode::Char('t')));
    assert_eq!(session.app.selected().unwrap().activity, Activity::Bike);
    session.app.trails = true;
    let mut pictures = PictureCache::new(Start::for_kitty(CELL), true);
    draw_and_load(&mut session, &mut pictures);
    let (spec, size) = map_result(&mut session, &mut messages, &mut pictures).await;
    size.unwrap();
    assert_eq!(spec.routes, [Routes::Cycling, Routes::Mtb]);
    let tiles = spec.frame.tiles().len();
    assert!(tiles > 1, "{tiles}");
    // The MTB layer stops after its first tile, and the picture keeps the cycling routes.
    assert_eq!(
        (asked(&server, "cycling"), asked(&server, "mtb")),
        (tiles, 1)
    );
    assert_eq!(session.app.map.shown.as_ref(), Some(&spec));
}
