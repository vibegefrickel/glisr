//! The overlay of the BfN and the sections of the stored areas on the picture of the map.

use tuilibr::pictures::shape::copies::Bitmap;

use super::*;
use crate::{
    map::{cache::TileFiles, layer::TileLayer},
    model::{AreaClass, AreaSection, AreaSource, AreaWrite},
    tui::routes::app::OVERLAY_PAUSE,
};

#[tokio::test]
async fn a_failing_overlay_asks_one_tile_and_then_waits() {
    let dir = tempfile::tempdir().unwrap();
    let server = Server::start(vec![("/osm/", Reply::ok(tile()))]).await;
    let (mut session, mut messages) = on_ridge(&dir, &server).await;
    let mut pictures = PictureCache::new(Start::for_kitty(CELL), true);
    draw_and_load(&mut session, &mut pictures);
    let (spec, size) = map_result(&mut session, &mut messages, &mut pictures).await;
    size.unwrap();
    assert!(spec.overlay);
    // The WMS answers 404: one request for the first tile of each half, and no more.
    let overlay = server
        .requests()
        .into_iter()
        .filter(|request| request.starts_with("/wms?"))
        .count();
    assert_eq!(overlay, 2);
    assert!(session.app.map.overlay_waits(Instant::now()));
    // The next picture leaves the overlay out until the pause ends.
    draw_and_load(&mut session, &mut pictures);
    let (next, _) = map_result(&mut session, &mut messages, &mut pictures).await;
    assert!(!next.overlay);
    assert!(
        !session
            .app
            .map
            .overlay_waits(Instant::now() + OVERLAY_PAUSE)
    );
}

#[tokio::test]
async fn a_half_of_the_overlay_that_loads_stays_and_starts_no_pause() {
    let dir = tempfile::tempdir().unwrap();
    // Only the layers of the "no night" half answer.
    let server = Server::start(vec![
        ("/osm/", Reply::ok(tile())),
        ("LAYERS=Naturschutzgebiete", Reply::ok(tile())),
    ])
    .await;
    let (mut session, mut messages) = on_ridge(&dir, &server).await;
    let mut pictures = PictureCache::new(Start::for_kitty(CELL), true);
    draw_and_load(&mut session, &mut pictures);
    let (spec, size) = map_result(&mut session, &mut messages, &mut pictures).await;
    size.unwrap();
    assert!(spec.overlay);
    let tiles = spec.frame.tiles().len();
    let requests = server.requests();
    let other = requests
        .iter()
        .filter(|request| request.contains("LAYERS=Naturparke"))
        .count();
    let no_night = requests
        .iter()
        .filter(|request| request.contains("LAYERS=Naturschutzgebiete"))
        .count();
    assert_eq!((other, no_night), (1, tiles));
    assert!(dir.path().join("tiles/bfn-no-night").is_dir());
    assert!(!dir.path().join("tiles/bfn-areas").exists());
    // The half that loaded stays: the overlay does not pause, and the next picture keeps it.
    assert!(!session.app.map.overlay_waits(Instant::now()));
    session.app.map.shown = None;
    draw_and_load(&mut session, &mut pictures);
    let (next, _) = map_result(&mut session, &mut messages, &mut pictures).await;
    assert!(next.overlay);
}

#[tokio::test]
async fn a_half_with_its_first_tile_in_the_cache_stays_when_its_other_tiles_fail() {
    let dir = tempfile::tempdir().unwrap();
    let answering = Server::start(vec![
        ("/osm/", Reply::ok(tile())),
        ("/wms?", Reply::ok(tile())),
    ])
    .await;
    let (mut session, mut messages) = on_ridge(&dir, &answering).await;
    let mut pictures = PictureCache::new(Start::for_kitty(CELL), true);
    draw_and_load(&mut session, &mut pictures);
    let (spec, size) = map_result(&mut session, &mut messages, &mut pictures).await;
    size.unwrap();
    assert!(spec.overlay);
    let tiles = spec.frame.tiles();
    assert!(tiles.len() > 1, "{tiles:?}");
    // Only the first tile of each half stays in the cache, and the WMS fails from now on.
    for layer in [TileLayer::OtherAreas, TileLayer::NoNight] {
        for placed in &tiles[1..] {
            std::fs::remove_file(TileFiles::of(&session.tiles.dir, layer, placed.tile).picture)
                .unwrap();
        }
    }
    let failing = Server::start(vec![
        ("/osm/", Reply::ok(tile())),
        ("/wms?", Reply::status(500)),
    ])
    .await;
    session.tiles.sources = Sources::below(failing.base());
    session.app.map.shown = None;
    draw_and_load(&mut session, &mut pictures);
    let (next, size) = map_result(&mut session, &mut messages, &mut pictures).await;
    size.unwrap();
    assert!(next.overlay);
    // The map tiles come from the cache, and each half asks only the tiles after its first.
    let requests = failing.requests();
    assert!(
        requests.iter().all(|request| request.starts_with("/wms?")),
        "{requests:?}"
    );
    assert_eq!(requests.len(), 2 * (tiles.len() - 1));
    // A half with a tile stays on the picture, so the overlay does not pause.
    assert!(!session.app.map.overlay_waits(Instant::now()));
    assert_eq!(session.app.map.shown.as_ref(), Some(&next));
}

/// Waits for the end of the map task, hands it to the session and gives its pixels.
async fn picture_of(
    session: &mut Session,
    messages: &mut mpsc::UnboundedReceiver<Msg>,
    pictures: &mut PictureCache,
) -> (MapSpec, RgbImage) {
    let message = tokio::time::timeout(Duration::from_secs(20), messages.recv())
        .await
        .unwrap()
        .unwrap();
    let Msg::MapRendered { spec, result } = message else {
        panic!("another message: {message:?}");
    };
    let Bitmap::Rgb(pixels) = result.as_ref().unwrap().bitmap.clone() else {
        panic!("the map has no RGB picture");
    };
    assert!(session.map_rendered(spec.clone(), result, pictures));
    (spec, pixels)
}

/// Stores one section of `class` over the whole tracked ridge, draws the map and gives the
/// colours of the pixels that differ from `plain`.
async fn marked_pixels(
    session: &mut Session,
    messages: &mut mpsc::UnboundedReceiver<Msg>,
    plain: &RgbImage,
    (source, class): (AreaSource, AreaClass),
) -> Vec<[u8; 3]> {
    let id = session.app.selected().unwrap().id;
    let section = AreaSection {
        source,
        class,
        name: "Invented Moor".to_owned(),
        area_id: "NSG01".to_owned(),
        from_m: 0,
        // Past the end of the ridge, so the section covers the whole track.
        to_m: 1_000_000,
    };
    let writes = AreaSource::ALL.map(|each| AreaWrite {
        source: each,
        sections: if each == source {
            vec![section.clone()]
        } else {
            Vec::new()
        },
        mark: true,
    });
    session
        .store
        .replace_areas(id, TrackKind::Tracked, &writes)
        .unwrap();
    session
        .app
        .areas_stored(session.store.adventures().unwrap());
    let mut pictures = PictureCache::new(Start::for_kitty(CELL), true);
    draw_and_load(session, &mut pictures);
    let (spec, marked) = picture_of(session, messages, &mut pictures).await;
    assert_eq!(spec.marks.len(), 1);
    plain
        .pixels()
        .zip(marked.pixels())
        .filter(|(before, after)| before != after)
        .map(|(_, after)| after.0)
        .collect()
}

#[tokio::test]
async fn the_stored_areas_mark_their_sections_in_their_colours() {
    let dir = tempfile::tempdir().unwrap();
    // The WMS does not answer, so only the sections of the store colour the picture.
    let server = Server::start(vec![("/osm/", Reply::ok(tile()))]).await;
    let (mut session, mut messages) = on_ridge(&dir, &server).await;
    let mut pictures = PictureCache::new(Start::for_kitty(CELL), true);
    session.app.area_overlay = false;
    draw_and_load(&mut session, &mut pictures);
    let (spec, plain) = picture_of(&mut session, &mut messages, &mut pictures).await;
    assert!(spec.marks.is_empty());
    session.app.area_overlay = true;
    let reddish = |&[red, green, _]: &[u8; 3]| red > green.saturating_add(60);
    // A nature reserve of OSM takes the green of the areas. Only a few pixels at the edges of
    // the tracks turn red.
    let area = (AreaSource::Osm, AreaClass::NatureReserve);
    let changed = marked_pixels(&mut session, &mut messages, &plain, area).await;
    let area_red = changed.iter().filter(|pixel| reddish(pixel)).count();
    assert!(
        changed
            .iter()
            .any(|&[red, green, blue]| green > red.saturating_add(60) && green > blue),
        "{changed:?}"
    );
    // A Naturschutzgebiet takes the red of "no night".
    let no_night = (AreaSource::Bfn, AreaClass::Naturschutzgebiet);
    let changed = marked_pixels(&mut session, &mut messages, &plain, no_night).await;
    let no_night_red = changed.iter().filter(|pixel| reddish(pixel)).count();
    assert!(no_night_red > 5 * area_red, "{no_night_red} {area_red}");
}
