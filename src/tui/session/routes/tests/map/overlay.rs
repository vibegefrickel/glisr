//! The overlay of the BfN on the picture of the map, and the picture without a band along the
//! sections of the stored areas.

use tuilibr::pictures::shape::copies::Bitmap;

use super::*;
use crate::{
    map::{cache::TileFiles, layer::TileLayer},
    model::{AreaClass, AreaMark, AreaSection, AreaSource, AreaWrite},
    tui::routes::{app::OVERLAY_PAUSE, draw::AREA_COLOR},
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
    // Only the layer of the Naturschutzgebiete answers.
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
    let parks = requests
        .iter()
        .filter(|request| request.contains("LAYERS=Nationalparke"))
        .count();
    let reserves = requests
        .iter()
        .filter(|request| request.contains("LAYERS=Naturschutzgebiete"))
        .count();
    assert_eq!((parks, reserves), (1, tiles));
    assert!(dir.path().join("tiles/bfn-nature-reserves").is_dir());
    assert!(!dir.path().join("tiles/bfn-national-parks").exists());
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
    for layer in [TileLayer::NationalParks, TileLayer::NatureReserves] {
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
#[tokio::test]
async fn an_offline_file_draws_the_areas_without_the_wms() {
    let dir = tempfile::tempdir().unwrap();
    let server = Server::start(vec![("/osm/", Reply::ok(tile()))]).await;
    let (mut session, mut messages) = on_ridge(&dir, &server).await;
    let wide = crate::areas::sections::Area {
        source: AreaSource::Bfn,
        class: AreaClass::Naturschutzgebiet,
        name: "Wide".to_owned(),
        id: "NSG01".to_owned(),
        shape: geo::MultiPolygon(vec![
            geo::Rect::new((-20.0, 30.0), (40.0, 70.0)).to_polygon(),
        ]),
    };
    let offline = tempfile::tempdir().unwrap();
    let source = crate::offline::bfn::fixture(offline.path(), vec![wide], (None, true));
    session.use_offline(Some(source));
    let mut pictures = PictureCache::new(Start::for_kitty(CELL), true);
    draw_and_load(&mut session, &mut pictures);
    let (spec, size) = map_result(&mut session, &mut messages, &mut pictures).await;
    size.unwrap();
    assert!(spec.overlay);
    assert!(
        server
            .requests()
            .iter()
            .all(|request| !request.starts_with("/wms?")),
        "{:?}",
        server.requests()
    );
    assert!(!session.app.map.overlay_waits(Instant::now()));
}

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

/// Stores a section of a Naturschutzgebiet of the BfN and a section of a nature reserve of OSM
/// over the whole tracked ridge.
fn store_sections(session: &mut Session) {
    let id = session.app.selected().unwrap().id;
    let section = |source, class| AreaSection {
        source,
        class,
        name: "Invented Moor".to_owned(),
        area_id: "NSG01".to_owned(),
        from_m: 0,
        // Past the end of the ridge, so the section covers the whole track.
        to_m: 1_000_000,
    };
    let writes = [
        AreaWrite {
            source: AreaSource::Bfn,
            sections: vec![section(AreaSource::Bfn, AreaClass::Naturschutzgebiet)],
            mark: AreaMark::Set,
        },
        AreaWrite {
            source: AreaSource::Osm,
            sections: vec![section(AreaSource::Osm, AreaClass::NatureReserve)],
            mark: AreaMark::Set,
        },
    ];
    session
        .store
        .replace_areas(
            id,
            TrackKind::Tracked,
            &session.store.stamp(id, TrackKind::Tracked),
            &writes,
        )
        .unwrap();
    session.app.reloaded(session.store.adventures().unwrap());
}

/// A pixel within a small distance of `color` in each channel.
fn near(pixel: [u8; 3], color: [u8; 3]) -> bool {
    pixel
        .iter()
        .zip(color)
        .all(|(&channel, wanted)| channel.abs_diff(wanted) < 40)
}

#[tokio::test]
async fn the_stored_sections_draw_no_band_along_the_track() {
    let dir = tempfile::tempdir().unwrap();
    // The WMS does not answer, so the picture has no overlay.
    let server = Server::start(vec![("/osm/", Reply::ok(tile()))]).await;
    let (mut session, mut messages) = on_ridge(&dir, &server).await;
    let mut pictures = PictureCache::new(Start::for_kitty(CELL), true);
    session.app.area_overlay = false;
    draw_and_load(&mut session, &mut pictures);
    let (spec, plain) = picture_of(&mut session, &mut messages, &mut pictures).await;
    assert!(!spec.overlay);
    store_sections(&mut session);
    session.app.area_overlay = true;
    draw_and_load(&mut session, &mut pictures);
    let (spec, with_sections) = picture_of(&mut session, &mut messages, &mut pictures).await;
    assert!(spec.overlay);
    let shown = session.app.selected().unwrap().clone();
    assert!(!session.app.shown_areas(&shown).unwrap().1.is_empty());
    // The equality with the picture without sections makes sure that no band of the areas lies
    // along the track.
    assert_eq!(with_sections, plain);
    let area_rgb = Palette::default().rgb(AREA_COLOR);
    assert!(
        !with_sections.pixels().any(|pixel| near(pixel.0, area_rgb)),
        "the colour of the areas lies along the track"
    );
}
