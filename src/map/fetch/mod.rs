//! The fetch of the tiles of one picture through the cache. A fresh tile needs no request. An
//! expired tile asks the server with its validators, and `304 Not Modified` keeps the file.
//! Without a network, an expired tile still shows. After the first failed connection, the other
//! tiles of the picture skip the network, so a map without a network does not wait for each
//! timeout.

#[cfg(test)]
mod tests;

use std::{
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
};

use anyhow::{Context, anyhow};
use jiff::Timestamp;
use reqwest::{
    StatusCode,
    header::{
        CACHE_CONTROL, ETAG, EXPIRES, HeaderMap, IF_MODIFIED_SINCE, IF_NONE_MATCH, LAST_MODIFIED,
    },
};

use super::{
    cache::{self, Cached, Meta, TileFiles},
    layer::{Sources, TileLayer},
    tiles::{Placed, TileId},
};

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
    /// A connection failed, so the other tiles take the cache only.
    offline: AtomicBool,
}

impl TileFetch {
    /// The fetch of one picture. `dir` is the tile cache.
    pub(crate) const fn new(client: reqwest::Client, sources: Sources, dir: PathBuf) -> Self {
        Self {
            client,
            sources,
            dir,
            offline: AtomicBool::new(false),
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
        let lane = async |first: usize| {
            let mut results = Vec::new();
            for &tile in placed.iter().skip(first).step_by(2) {
                results.push((tile, self.tile(layer, tile.tile, now).await));
            }
            results
        };
        let (even, odd) = tokio::join!(lane(0), lane(1));
        let mut tiles = Tiles::default();
        for (placed, result) in even.into_iter().chain(odd) {
            match result {
                Ok(fetched) => {
                    if fetched.downloaded {
                        tiles.downloaded += u64::try_from(fetched.bytes.len()).unwrap_or(u64::MAX);
                    }
                    tiles.arrived.push((placed, fetched.bytes));
                }
                Err(error) => tiles.errors.push(format!("{error:#}")),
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
        let cached = cache::read(&files).unwrap_or_else(|error| {
            tracing::warn!(%error, path = %files.picture.display(), "read a map tile");
            None
        });
        if let Some(cached) = cached.as_ref().filter(|cached| cached.is_fresh(now)) {
            return Ok(from_cache(cached));
        }
        if self.offline.load(Ordering::Relaxed) {
            return expired(cached, anyhow!("no connection to the tile server"));
        }
        let url = self.sources.url(layer, tile);
        let mut request = self.client.get(&url);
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
                self.offline.store(true, Ordering::Relaxed);
                let error = anyhow::Error::new(error).context(format!("request {url}"));
                return expired(cached, error);
            }
        };
        let status = response.status();
        let meta = meta_of(response.headers(), cached.as_ref(), now);
        if status == StatusCode::NOT_MODIFIED
            && let Some(cached) = cached
        {
            if let Err(error) = cache::write_meta(&files, &meta) {
                tracing::warn!(%error, path = %files.meta.display(), "write a tile expiry");
            }
            return Ok(from_cache(&cached));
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
        if image::guess_format(&bytes).ok() != Some(image::ImageFormat::Png) {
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
/// stays.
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
