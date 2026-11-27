//! The task of the tile map: the fetch of the tiles of the box through the cache, with the
//! overlay of the BfN after `ga`, the picture with the areas and the tracks, and then the trim of
//! the cache to its cap. One task runs at a
//! time. The task sends `Msg::MapRendered` before the trim, and the session puts the picture
//! into the shared picture store.

use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

use jiff::Timestamp;
use tuilibr::{pictures::shape::copies::Bitmap, terminal::Palette};

use super::Session;
use crate::{
    areas::sections,
    http,
    map::{
        MapPicture, MapSpec, cache,
        fetch::{Blocked, TileFetch},
        layer::{Sources, TileLayer},
        render::{self, AREA_COLOR, Highlight, Look, NO_NIGHT_COLOR, Overlay, Scene, TrackLine},
        tiles::Placed,
    },
    msg::Msg,
    tui::{pictures::PictureCache, routes::draw::track_color},
};

/// The wait for one tile. A slow tile server leaves the braille map on the screen meanwhile.
const TIMEOUT: Duration = Duration::from_secs(10);

/// The wait for the connection of a tile request. A connection that stalls, for example on a
/// network without an uplink, then fails as a connect error, and the other tiles take the cache
/// at once. A slow answer of a server that is reachable still gets `TIMEOUT`.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(3);

/// Where the tiles come from and where they stay.
#[derive(Debug, Clone)]
pub(crate) struct MapTiles {
    /// The URL templates of the servers. A test points them at a local server.
    pub(crate) sources: Sources,
    /// The tile cache, `~/.cache/glisr/tiles`.
    pub(crate) dir: PathBuf,
    /// The cap of the cache in bytes, from `map.cache_mib`.
    pub(crate) cap: u64,
    /// How the render softens the tiles, from `map.saturation` and `map.fade`.
    pub(crate) look: Look,
    /// The layers whose server blocked us. The pictures share it, so the wait lasts 10 minutes.
    pub(crate) blocked: Blocked,
}

impl Session {
    /// Starts the task of the map that the last draw wanted. `palette` gives the colours of the
    /// tracks, so the picture matches the braille map and the legend.
    pub(crate) fn load_map(&mut self, palette: Palette) {
        let Some(spec) = self.app.map.next_load(Instant::now()).cloned() else {
            return;
        };
        let Some(shapes) = self.app.shapes.get(&spec.adventure) else {
            return;
        };
        let highlights: Vec<Highlight> = spec
            .marks
            .iter()
            .filter_map(|mark| {
                let shape = shapes.get(mark.kind)?;
                Some(Highlight {
                    lines: sections::pieces(&shape.lines, &shape.metres, mark.from_m, mark.to_m),
                    color: if mark.no_night {
                        NO_NIGHT_COLOR
                    } else {
                        AREA_COLOR
                    },
                })
            })
            .collect();
        let tracks: Vec<TrackLine> = spec
            .strokes
            .iter()
            .filter_map(|stroke| {
                let shape = shapes.get(stroke.kind)?;
                Some(TrackLine {
                    lines: shape.lines.clone(),
                    color: palette.rgb(track_color(stroke.kind)),
                    bright: stroke.bright,
                    marked: stroke.marked,
                })
            })
            .collect();
        let scene = Scene {
            overlays: Vec::new(),
            highlights,
            tracks,
            pins: spec.pins.clone(),
        };
        self.app.map.loading = Some(spec.clone());
        let tiles = self.tiles.clone();
        let tx = self.tx.clone();
        tokio::spawn(async move {
            let (result, downloaded) = picture(&tiles, &spec, scene).await;
            if let Err(error) = &result {
                tracing::warn!(error, adventure = spec.adventure.0, "draw the map");
            }
            if tx.send(Msg::MapRendered { spec, result }).is_err() {
                tracing::debug!("the loop ended before the map arrived");
            }
            // The trim scans the whole cache, so it runs after the picture went out.
            if downloaded > 0 {
                trim(tiles).await;
            }
        });
    }

    /// A map task ended. The picture goes into the store, or the map keeps the braille dots and
    /// the error shows below the box.
    pub(crate) fn map_rendered(
        &mut self,
        spec: MapSpec,
        result: Result<MapPicture, String>,
        pictures: &mut PictureCache,
    ) -> bool {
        let now = Instant::now();
        let result = result.map(|picture| {
            if picture.overlay_error.is_some() {
                self.app.map.overlay_failed(now);
            }
            pictures.insert_map(picture.bitmap);
            picture.missing
        });
        self.app.map.rendered(spec, result, now);
        true
    }
}

/// The tiles of `spec` from the cache or the servers, then the picture, and the bytes that came
/// from the servers. A picture with no tile at all is an error. A missing tile leaves a gap. A
/// missing tile of the overlay leaves no area there and does not count as a gap.
async fn picture(
    tiles: &MapTiles,
    spec: &MapSpec,
    mut scene: Scene,
) -> (Result<MapPicture, String>, u64) {
    let client = match http::http_client_with_connect(TIMEOUT, CONNECT_TIMEOUT) {
        Ok(client) => client,
        Err(error) => return (Err(format!("{error:#}")), 0),
    };
    let fetch = TileFetch::new(
        client,
        tiles.sources.clone(),
        tiles.dir.clone(),
        tiles.blocked.clone(),
    );
    let fetched = fetch
        .all(spec.layer, &spec.frame.tiles(), Timestamp::now())
        .await;
    let mut downloaded = fetched.downloaded;
    let overlay_error = if spec.overlay && !fetched.arrived.is_empty() {
        let overlays = overlays(&fetch, &spec.frame.tiles()).await;
        downloaded += overlays.downloaded;
        // A half that loaded stays on the picture, and only an overlay without any half
        // starts the pause.
        let error = overlays.error.filter(|_| overlays.halves.is_empty());
        scene.overlays = overlays.halves;
        error
    } else {
        None
    };
    if let Some(error) = fetched.errors.first() {
        tracing::warn!(error, missing = fetched.errors.len(), "fetch the map tiles");
    }
    if fetched.arrived.is_empty() {
        let error = fetched
            .errors
            .into_iter()
            .next()
            .unwrap_or_else(|| "the map has no tile".to_owned());
        return (Err(error), downloaded);
    }
    let frame = spec.frame;
    let look = tiles.look;
    let missing = fetched.errors.len();
    let result = tokio::task::spawn_blocking(move || MapPicture {
        overlay_error,
        bitmap: Bitmap::Rgb(render::render(&frame, &fetched.arrived, &scene, look)),
        missing,
    })
    .await
    .map_err(|error| format!("draw the map: {error}"));
    (result, downloaded)
}

/// The halves of the overlay of the BfN that loaded, the bytes that came from the server, and
/// the first error of a half that failed.
#[derive(Debug, Default)]
struct Overlays {
    halves: Vec<Overlay>,
    downloaded: u64,
    error: Option<String>,
}

/// The two halves of the overlay of the BfN. Each half asks for its first tile alone: when that
/// tile fails without a copy in the cache, the half stops, so a WMS that fails gets one request
/// per half and not one per tile. The other half still loads. A later tile that fails leaves no
/// area there.
async fn overlays(fetch: &TileFetch, tiles: &[Placed]) -> Overlays {
    let mut overlays = Overlays::default();
    let Some((first, rest)) = tiles.split_first() else {
        return overlays;
    };
    for (layer, color, strength) in [
        (TileLayer::OtherAreas, AREA_COLOR, 0.30),
        (TileLayer::NoNight, NO_NIGHT_COLOR, 0.55),
    ] {
        let head = fetch.all(layer, &[*first], Timestamp::now()).await;
        overlays.downloaded += head.downloaded;
        if let Some(error) = head.errors.into_iter().next() {
            tracing::warn!(
                error,
                layer = layer.key(),
                "the overlay of the areas does not load"
            );
            overlays.error.get_or_insert(error);
            continue;
        }
        let mut tail = fetch.all(layer, rest, Timestamp::now()).await;
        if let Some(error) = tail.errors.first() {
            tracing::warn!(error, missing = tail.errors.len(), "fetch the area overlay");
        }
        overlays.downloaded += tail.downloaded;
        tail.arrived.extend(head.arrived);
        overlays.halves.push(Overlay {
            tiles: tail.arrived,
            color,
            strength,
        });
    }
    overlays
}

/// Erases the tiles with the oldest access time until the cache fits its cap.
async fn trim(tiles: MapTiles) {
    let trimmed = tokio::task::spawn_blocking(move || cache::trim(&tiles.dir, tiles.cap)).await;
    match trimmed {
        Ok(Ok(trimmed)) if trimmed.tiles > 0 => tracing::info!(
            tiles = trimmed.tiles,
            bytes = trimmed.bytes,
            "the tile cache erased its oldest tiles"
        ),
        Ok(Ok(_)) => {}
        Ok(Err(error)) => tracing::warn!(%error, "trim the tile cache"),
        Err(error) => tracing::warn!(%error, "the trim of the tile cache stopped"),
    }
}
