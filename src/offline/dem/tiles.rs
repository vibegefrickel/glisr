//! The tiles of one import in memory: at most `KEPT` at a time.

use std::{
    collections::VecDeque,
    fs::File,
    io::BufReader,
    path::{Path, PathBuf},
};

use anyhow::Context;

use super::{Cell, cell_of, decode::decode, file_name, grid::Grid};
use crate::model::Coordinate;

/// The decoded tiles that stay in memory. A tile takes about 4 MB.
const KEPT: usize = 4;

/// The tiles of the directory `directory`, read when a point needs them.
#[derive(Debug)]
pub(crate) struct Tiles {
    directory: PathBuf,
    /// The oldest tile first. A missing or broken tile is `None`, so `read` opens it only once.
    loaded: VecDeque<(Cell, Option<Grid>)>,
}

impl Tiles {
    /// Reads from `directory`. A missing directory gives no value.
    pub(crate) fn new(directory: &Path) -> Self {
        Self {
            directory: directory.to_path_buf(),
            loaded: VecDeque::new(),
        }
    }

    /// The elevation at `at` in metres, or `None` without a tile or a value there.
    pub(crate) fn elevation(&mut self, at: Coordinate) -> Option<f64> {
        let cell = cell_of(at.latitude, at.longitude);
        let index = if let Some(index) = self.loaded.iter().position(|(loaded, _)| *loaded == cell)
        {
            index
        } else {
            if self.loaded.len() == KEPT {
                self.loaded.pop_front();
            }
            let grid = self.read(cell);
            self.loaded.push_back((cell, grid));
            self.loaded.len() - 1
        };
        self.loaded[index].1.as_ref()?.elevation(at)
    }

    /// Decodes the tile of `cell`. A broken file goes to the log and counts as missing.
    fn read(&self, cell: Cell) -> Option<Grid> {
        let path = self.directory.join(file_name(cell));
        let file = File::open(&path).ok()?;
        decode(BufReader::new(file))
            .with_context(|| format!("read {}", path.display()))
            .map_err(|error| tracing::warn!("{error:#}"))
            .ok()
    }
}
