//! The fetch against the local test server and a temporary cache. No test asks a tile server.

mod disk;
mod downloads;
mod failures;

use std::path::Path;

use super::*;
use crate::{
    http::{
        http_client, http_client_with_connect,
        server::{Reply, Server},
    },
    model::MapLayer,
};

const TILE: TileId = TileId {
    zoom: 12,
    x: 2170,
    y: 1386,
};

/// The path of `TILE` below the test server.
const PATH: &str = "/osm/12/2170/1386.png";

fn now() -> Timestamp {
    "2026-11-26T10:00:00Z".parse().unwrap()
}

/// More than 7 days after `now`, so a tile without an expiry is old.
fn later() -> Timestamp {
    "2026-12-10T10:00:00Z".parse().unwrap()
}

fn fetch(base: &str, dir: &Path) -> TileFetch {
    let client = http_client(Duration::from_millis(500)).unwrap();
    TileFetch::new(
        client,
        Sources::below(base),
        dir.to_path_buf(),
        Blocked::default(),
    )
}

/// A base URL where no server listens.
async fn closed_base() -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    drop(listener);
    base
}

/// A tile body: the signature of a PNG file, then `text`. The fetch checks only the signature.
fn png(text: &str) -> Vec<u8> {
    [b"\x89PNG\r\n\x1a\n".as_slice(), text.as_bytes()].concat()
}

fn other(x: u32) -> TileId {
    TileId { x, ..TILE }
}
