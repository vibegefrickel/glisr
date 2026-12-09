//! The fetch of the tiles of one picture through the cache. A fresh tile needs no request. An
//! expired tile asks the server with its validators, and `304 Not Modified` keeps the file.
//! Without a network, an expired tile still shows. After the first failed connection, the other
//! tiles of the picture skip the network, so a map without a network does not wait for each
//! tile. A timeout of one tile is no failed connection: a slow tile of the WMS of the BfN does
//! not stop the other tiles.

/// `true` for the bytes of a PNG picture: a tile of the cache or of a server.
fn is_png(bytes: &[u8]) -> bool {
    image::guess_format(bytes).ok() == Some(image::ImageFormat::Png)
}

#[cfg(test)]
mod tests;

use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use anyhow::{Context, anyhow};
use jiff::Timestamp;
use reqwest::{
    StatusCode,
    header::{
        CACHE_CONTROL, ETAG, EXPIRES, HeaderMap, IF_MODIFIED_SINCE, IF_NONE_MATCH, LAST_MODIFIED,
        REFERER,
    },
};

use super::{
    cache::{self, Cached, Meta, TileFiles},
    layer::{Sources, TileLayer},
    tiles::{Placed, TileId},
};

/// The wait before a layer asks its server again after `403`, `418` or `429`, as the overlay of
/// the BfN waits after a failure.
pub(crate) const BLOCK_PAUSE: Duration = Duration::from_mins(10);

/// The servers that answered "blocked" or "too fast". The key is the host and the port of a
/// tile URL, so all layers of one server wait together, as the two BfN layers do. The session
/// shares one value between the pictures, so the wait outlasts one picture.
#[derive(Debug, Clone)]
pub(crate) struct Blocked {
    pause: Duration,
    since: Arc<Mutex<HashMap<String, Instant>>>,
}

impl Default for Blocked {
    fn default() -> Self {
        Self::with_pause(BLOCK_PAUSE)
    }
}

impl Blocked {
    /// A value with its own wait, so a test needs no long pause.
    pub(crate) fn with_pause(pause: Duration) -> Self {
        Self {
            pause,
            since: Arc::default(),
        }
    }

    /// Notes that the server of `url`, a tile URL or `Sources::server`, blocks glisr now.
    fn block(&self, url: &str) {
        let mut since = self.since.lock().unwrap_or_else(PoisonError::into_inner);
        since.insert(server_of(url), Instant::now());
    }

    /// `true` while the wait of the server of `url` runs.
    fn blocks(&self, url: &str) -> bool {
        let since = self.since.lock().unwrap_or_else(PoisonError::into_inner);
        since
            .get(&server_of(url))
            .is_some_and(|at| at.elapsed() < self.pause)
    }
}

/// The host and the port of a URL or a URL template. A URL that does not parse stands for itself.
fn server_of(url: &str) -> String {
    reqwest::Url::parse(url)
        .ok()
        .and_then(|parsed| {
            let host = parsed.host_str()?;
            Some(match parsed.port_or_known_default() {
                Some(port) => format!("{host}:{port}"),
                None => host.to_owned(),
            })
        })
        .unwrap_or_else(|| url.to_owned())
}

/// `true` for the statuses with which a tile server says "blocked" or "too fast".
const fn is_block(status: StatusCode) -> bool {
    matches!(status.as_u16(), 403 | 418 | 429)
}

/// One tile and whether it came from the server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Fetched {
    pub(crate) bytes: Vec<u8>,
    pub(crate) downloaded: bool,
}

/// The tiles of one picture: the tiles that arrived, the bytes that came from the servers, and
/// the error of each missing tile.
#[derive(Debug, Default)]
pub(crate) struct Tiles {
    pub(crate) arrived: Vec<(Placed, Vec<u8>)>,
    pub(crate) downloaded: u64,
    pub(crate) errors: Vec<String>,
}

/// The client, the servers and the cache of the tiles of one picture.
#[derive(Debug)]
pub(crate) struct TileFetch {
    client: reqwest::Client,
    sources: Sources,
    dir: PathBuf,
    /// A connection failed, so the other tiles take the cache only. A timeout does not count.
    offline: AtomicBool,
    /// A server answered "blocked": the tiles of that server take the cache only.
    blocked: Blocked,
}

impl TileFetch {
    /// The fetch of one picture. `dir` is the tile cache.
    pub(crate) const fn new(
        client: reqwest::Client,
        sources: Sources,
        dir: PathBuf,
        blocked: Blocked,
    ) -> Self {
        Self {
            client,
            sources,
            dir,
            offline: AtomicBool::new(false),
            blocked,
        }
    }

    /// The tiles of `placed`, in two lanes of one request each, as a browser does.
    pub(crate) async fn all(
        &self,
        layer: impl Into<TileLayer>,
        placed: &[Placed],
        now: Timestamp,
    ) -> Tiles {
        let layer = layer.into();
        // A wide box at a low zoom repeats the world: the fetch asks each URL once.
        let mut unique: Vec<TileId> = Vec::new();
        for tile in placed {
            if !unique.contains(&tile.tile) {
                unique.push(tile.tile);
            }
        }
        let lane = async |first: usize| {
            let mut results = Vec::new();
            for &tile in unique.iter().skip(first).step_by(2) {
                results.push((tile, self.tile(layer, tile, now).await));
            }
            results
        };
        let (even, odd) = tokio::join!(lane(0), lane(1));
        let mut tiles = Tiles::default();
        let mut results: HashMap<TileId, Fetched> = HashMap::new();
        for (tile, result) in even.into_iter().chain(odd) {
            match result {
                Ok(fetched) => {
                    if fetched.downloaded {
                        tiles.downloaded += u64::try_from(fetched.bytes.len()).unwrap_or(u64::MAX);
                    }
                    results.insert(tile, fetched);
                }
                Err(error) => tiles.errors.push(format!("{error:#}")),
            }
        }
        for &tile in placed {
            if let Some(fetched) = results.get(&tile.tile) {
                tiles.arrived.push((tile, fetched.bytes.clone()));
            }
        }
        tiles
    }

    /// One tile: from the cache while it is fresh, else from the server. Without an answer, an
    /// expired tile of the cache stands in.
    pub(crate) async fn tile(
        &self,
        layer: impl Into<TileLayer>,
        tile: TileId,
        now: Timestamp,
    ) -> anyhow::Result<Fetched> {
        let layer = layer.into();
        let files = TileFiles::of(&self.dir, layer, tile);
        // A short file after a crash is no picture, so it asks the server again.
        let cached = cache::read(&files)
            .unwrap_or_else(|error| {
                tracing::warn!(%error, path = %files.picture.display(), "read a map tile");
                None
            })
            .filter(|cached| is_png(&cached.bytes));
        if let Some(cached) = cached.as_ref().filter(|cached| cached.is_fresh(now)) {
            return Ok(from_cache(cached));
        }
        if self.offline.load(Ordering::Relaxed) {
            return expired(cached, anyhow!("no connection to the tile server"));
        }
        let url = self.sources.url(layer, tile);
        let server = self.sources.server(layer);
        if self.blocked.blocks(&server) {
            return expired(cached, anyhow!("the tile server blocks the requests"));
        }
        let mut request = self.client.get(&url);
        if matches!(layer, TileLayer::Routes(_)) {
            request = request.header(REFERER, super::layer::WAYMARKED_REFERER);
        }
        if let Some(meta) = cached.as_ref().and_then(|cached| cached.meta.as_ref()) {
            if let Some(etag) = &meta.etag {
                request = request.header(IF_NONE_MATCH, etag);
            }
            if let Some(modified) = &meta.last_modified {
                request = request.header(IF_MODIFIED_SINCE, modified);
            }
        }
        let response = match request.send().await {
            Ok(response) => response,
            Err(error) => {
                // A slow server is no lost connection: the WMS of the BfN takes several seconds
                // for one tile at a small zoom, and the other tiles still come.
                if error.is_connect() {
                    self.offline.store(true, Ordering::Relaxed);
                }
                let error = anyhow::Error::new(error).context(format!("request {url}"));
                return expired(cached, error);
            }
        };
        let status = response.status();
        // Only a `304` keeps the old validators: a new tile brings its own or none.
        let old = cached
            .as_ref()
            .filter(|_| status == StatusCode::NOT_MODIFIED);
        let meta = meta_of(response.headers(), old, now);
        if status == StatusCode::NOT_MODIFIED
            && let Some(cached) = cached
        {
            if let Err(error) = cache::write_meta(&files, &meta) {
                tracing::warn!(%error, path = %files.meta.display(), "write a tile expiry");
            }
            return Ok(from_cache(&cached));
        }
        if is_block(status) {
            self.blocked.block(&server);
        }
        if !status.is_success() {
            return expired(cached, anyhow!("request {url}: HTTP status {status}"));
        }
        let bytes = match response
            .bytes()
            .await
            .with_context(|| format!("read {url}"))
        {
            Ok(bytes) => bytes.to_vec(),
            Err(error) => return expired(cached, error),
        };
        // A proxy or a captive portal can answer with a page of HTML and the status 200. Such an
        // answer must not stay in the cache as a fresh tile.
        if !is_png(&bytes) {
            return expired(
                cached,
                anyhow!("request {url}: the answer is no PNG picture"),
            );
        }
        if let Err(error) = cache::write(&files, &bytes, &meta) {
            tracing::warn!(%error, path = %files.picture.display(), "write a map tile");
        }
        Ok(Fetched {
            bytes,
            downloaded: true,
        })
    }
}

/// A tile of the cache, with no request.
fn from_cache(cached: &Cached) -> Fetched {
    Fetched {
        bytes: cached.bytes.clone(),
        downloaded: false,
    }
}

/// The expired tile of the cache when the server gives none, else the error.
fn expired(cached: Option<Cached>, error: anyhow::Error) -> anyhow::Result<Fetched> {
    let Some(cached) = cached else {
        return Err(error);
    };
    tracing::debug!(
        error = format!("{error:#}"),
        "an expired map tile stands in"
    );
    Ok(from_cache(&cached))
}

/// The expiry and the validators of an answer. A `304` can leave out a validator, so the old one
/// of `cached` stays.
fn meta_of(headers: &HeaderMap, cached: Option<&Cached>, now: Timestamp) -> Meta {
    let text = |name| headers.get(name).and_then(|value| value.to_str().ok());
    let old = cached.and_then(|cached| cached.meta.as_ref());
    Meta {
        expires: cache::expiry(now, text(CACHE_CONTROL), text(EXPIRES)),
        etag: text(ETAG)
            .map(str::to_owned)
            .or_else(|| old.and_then(|meta| meta.etag.clone())),
        last_modified: text(LAST_MODIFIED)
            .map(str::to_owned)
            .or_else(|| old.and_then(|meta| meta.last_modified.clone())),
    }
}
