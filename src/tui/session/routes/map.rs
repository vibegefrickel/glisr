//! The task of the tile map: the fetch of the tiles of the box through the cache, with the
//! overlay of the BfN after `za`, the picture with the areas and the tracks, and then the trim of
//! the cache to its cap. One task runs at a time. The task sends `Msg::MapRendered` before the
//! trim, and the session puts the picture into the shared picture store.

use std::{
    path::PathBuf,
    sync::{Arc, Mutex, OnceLock, PoisonError},
    time::{Duration, Instant},
};

use jiff::Timestamp;
use ratatui::style::Color;
use tuilibr::{pictures::shape::copies::Bitmap, terminal::Palette};

use geo::{MultiPolygon, Rect};

use super::Session;
use crate::{
    areas, http,
    map::{
        MapPicture, MapSpec, cache,
        fetch::{Blocked, TileFetch},
        layer::{Routes, Sources, TileLayer},
        render::{self, Look, Overlay, Scene, TrackLine},
        tiles::{MapFrame, Placed},
    },
    model::PoiGroup,
    msg::Msg,
    offline::Source,
    tui::{
        pictures::PictureCache,
        routes::draw::{AREA_COLOR, MARKER_COLOR, poi_color, track_alpha, track_color},
        session::task,
    },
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
    /// The layers whose server blocked glisr. The pictures share it, so the wait lasts 10 minutes.
    pub(crate) blocked: Blocked,
    /// The one client of all pictures, so the connections stay open across zooms and pans.
    pub(crate) client: Arc<OnceLock<reqwest::Client>>,
    /// The time of the last trim and whether one runs.
    pub(crate) trimmer: Arc<Mutex<Trimmer>>,
}

/// The wait between two trims. A trim scans every file of the cache.
const TRIM_EVERY: Duration = Duration::from_secs(300);

/// The throttle of the trim: at most one at a time, and one per `TRIM_EVERY`.
#[derive(Debug, Default)]
pub(crate) struct Trimmer {
    last: Option<Instant>,
    running: bool,
}

impl Trimmer {
    /// Whether a trim can start at `now`. The first trim of a session can. A `true` marks it as
    /// running.
    pub(crate) fn begin(&mut self, now: Instant) -> bool {
        let due = !self.running
            && self
                .last
                .is_none_or(|last| now.duration_since(last) >= TRIM_EVERY);
        if due {
            self.running = true;
            self.last = Some(now);
        }
        due
    }

    /// The trim ended.
    pub(crate) const fn finish(&mut self) {
        self.running = false;
    }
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
        let tracks: Vec<TrackLine> = spec
            .strokes
            .iter()
            .filter_map(|stroke| {
                let shape = shapes.get(stroke.kind)?;
                Some(TrackLine {
                    lines: shape.lines.clone(),
                    color: palette.rgb(track_color(stroke.kind)),
                    alpha: track_alpha(stroke.kind, stroke.top),
                    bright: stroke.top,
                    marked: stroke.top,
                })
            })
            .collect();
        let scene = Scene {
            overlays: Vec::new(),
            areas: Vec::new(),
            tracks,
            pins: spec.pins.clone(),
            poi_colors: PoiGroup::ALL.map(|group| palette.rgb(poi_color(group))),
            pin_ring: palette.rgb(Color::Black),
            area_color: palette.rgb(AREA_COLOR),
            wide: false,
            marker: spec.marker,
            marker_color: palette.rgb(MARKER_COLOR),
        };
        self.app.map.loading = Some(spec.clone());
        let tiles = self.tiles.clone();
        let offline = self.offline.clone();
        let tx = self.tx.clone();
        tokio::spawn(async move {
            let work = {
                let (tiles, spec) = (tiles.clone(), spec.clone());
                async move { Ok::<_, String>(picture(&tiles, &spec, scene, offline).await) }
            };
            // A panic of the work gives an error, so the loading mark of the map clears.
            let (result, downloaded) = task::caught(work)
                .await
                .unwrap_or_else(|error| (Err(error), 0));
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
        // An edit or an import came while the task ran, so its picture shows the old tracks.
        if std::mem::take(&mut self.app.map.stale) {
            self.app.map.loading = None;
            return true;
        }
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
/// from the servers. A picture without any tile is an error. A missing tile leaves a gap. The
/// protected areas come from the offline file, else from the WMS of the BfN. A missing tile of
/// an overlay leaves no area or route there and does not count as a gap.
async fn picture(
    tiles: &MapTiles,
    spec: &MapSpec,
    mut scene: Scene,
    offline: Option<Source>,
) -> (Result<MapPicture, String>, u64) {
    let client = match tiles.client.get() {
        Some(client) => client.clone(),
        None => match http::http_client_with_connect(TIMEOUT, CONNECT_TIMEOUT) {
            Ok(client) => tiles.client.get_or_init(|| client).clone(),
            Err(error) => return (Err(format!("{error:#}")), 0),
        },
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
    let local = if spec.overlay && !fetched.arrived.is_empty() {
        let frame = spec.frame;
        tokio::task::spawn_blocking(move || offline_areas(offline.as_ref(), &frame))
            .await
            .ok()
            .flatten()
    } else {
        None
    };
    let overlay_error = if let Some(areas) = local {
        scene.areas = areas;
        None
    } else if spec.overlay && !fetched.arrived.is_empty() {
        let overlays = overlays(&fetch, &spec.frame.tiles(), &bfn_halves(scene.area_color)).await;
        downloaded += overlays.downloaded;
        // A half that loaded stays on the picture, and only an overlay without any half
        // starts the pause.
        let error = overlays.error.filter(|_| overlays.halves.is_empty());
        scene.overlays = overlays.halves;
        error
    } else {
        None
    };
    if !spec.routes.is_empty() && !fetched.arrived.is_empty() {
        let layers: Vec<_> = spec
            .routes
            .iter()
            .map(|&routes| Half::routes(routes))
            .collect();
        let routes = overlays(&fetch, &spec.frame.tiles(), &layers).await;
        downloaded += routes.downloaded;
        scene.overlays.extend(routes.halves);
    }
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

/// The protected areas in the box of `frame` from the offline file. `None` without a file that
/// opens, or after a failed read, so the WMS of the BfN answers.
fn offline_areas(offline: Option<&Source>, frame: &MapFrame) -> Option<Vec<MultiPolygon<f64>>> {
    let file = offline?.open()?;
    let south_west = frame.coordinate_at((0.0, f64::from(frame.height)));
    let north_east = frame.coordinate_at((f64::from(frame.width), 0.0));
    let rect = Rect::new(
        (south_west.longitude, south_west.latitude),
        (north_east.longitude, north_east.latitude),
    );
    areas::map_shapes(&file, rect)
        .inspect_err(|error| tracing::warn!("read the offline areas of the map: {error:#}"))
        .ok()
}

/// The halves of the overlay of the BfN that loaded, the bytes that came from the server, and
/// the first error of a half that failed.
#[derive(Debug, Default)]
struct Overlays {
    halves: Vec<Overlay>,
    downloaded: u64,
    error: Option<String>,
}

/// One layer of an overlay: its tiles, its colour and the alpha of a full pixel.
struct Half {
    layer: TileLayer,
    color: Option<[u8; 3]>,
    strength: f64,
}

impl Half {
    /// A kind of route of Waymarked Trails in its own colours. The tracks on top stay clear.
    const fn routes(routes: Routes) -> Self {
        Self {
            layer: TileLayer::Routes(routes),
            color: None,
            strength: 0.8,
        }
    }
}

/// The halves of the BfN, both in the one colour of the areas.
fn bfn_halves(color: [u8; 3]) -> [Half; 2] {
    let half = |layer| Half {
        layer,
        color: Some(color),
        strength: 0.38,
    };
    [
        half(TileLayer::NationalParks),
        half(TileLayer::NatureReserves),
    ]
}

/// The layers of an overlay: the two halves of the BfN or the kinds of routes. Each layer asks
/// for its first tile alone: when that tile fails without a copy in the cache, the layer stops,
/// so a server that fails gets one request per layer and not one per tile. The other layers
/// still load. A later tile that fails leaves no area or route there.
async fn overlays(fetch: &TileFetch, tiles: &[Placed], halves: &[Half]) -> Overlays {
    let mut overlays = Overlays::default();
    let Some((first, rest)) = tiles.split_first() else {
        return overlays;
    };
    for &Half {
        layer,
        color,
        strength,
    } in halves
    {
        let head = fetch.all(layer, &[*first], Timestamp::now()).await;
        overlays.downloaded += head.downloaded;
        if let Some(error) = head.errors.into_iter().next() {
            tracing::warn!(error, layer = layer.key(), "an overlay does not load");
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

/// Erases the tiles with the oldest access time until the cache fits its cap. The map task and
/// the sheet call it after their downloads.
pub(super) async fn trim(tiles: MapTiles) {
    let begun = tiles
        .trimmer
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .begin(Instant::now());
    if !begun {
        return;
    }
    let trimmer = Arc::clone(&tiles.trimmer);
    let trimmed = tokio::task::spawn_blocking(move || cache::trim(&tiles.dir, tiles.cap)).await;
    trimmer
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .finish();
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_trim_runs_first_at_once_then_once_per_wait_and_never_twice() {
        let start = Instant::now();
        let mut trimmer = Trimmer::default();
        assert!(trimmer.begin(start));
        assert!(!trimmer.begin(start + TRIM_EVERY * 2), "one runs");
        trimmer.finish();
        assert!(!trimmer.begin(start + TRIM_EVERY / 2), "too soon");
        assert!(trimmer.begin(start + TRIM_EVERY));
    }
}
