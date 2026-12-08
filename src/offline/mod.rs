//! The offline copy of the OSM data for the Routes tab: the POIs, the protected areas, the places
//! and the coverage of the regions of `offline.regions`, in the SQLite file
//! `<data dir>/offline/osm.sqlite3`. `glisr data update` builds it with osmium-tool, and
//! `glisr data status` describes it. Only this module opens the file.

pub(crate) mod bfn;
pub(crate) mod dem;
pub(crate) mod download;
pub(crate) mod feature;
mod filter;
pub(crate) mod osmium;
mod poly;
pub(crate) mod read;
mod schema;
mod shape;
pub(crate) mod states;
#[cfg(test)]
pub(crate) mod testing;
pub(crate) mod update;

use std::{
    io::Write,
    path::{Path, PathBuf},
};

pub(crate) use download::GEOFABRIK;

use crate::{
    config::{Network, OfflineConfig},
    paths::Paths,
};

/// The offline file of `paths`.
pub(crate) fn file(paths: &Paths) -> PathBuf {
    file_in(&paths.offline_dir())
}

/// Where the offline file is and when the web may answer instead. Tasks take a copy.
#[derive(Debug, Clone)]
pub(crate) struct Source {
    path: PathBuf,
    network: Network,
}

impl Source {
    /// Keeps the path and the network rule, so a task needs no `Paths` and no `Config`.
    pub(crate) fn new(paths: &Paths, config: &OfflineConfig) -> Self {
        Self {
            path: file(paths),
            network: config.network,
        }
    }

    /// Opens the file for a read. A missing or broken file gives `None`, so the web answers.
    pub(crate) fn open(&self) -> Option<read::Offline> {
        match read::Offline::open(&self.path) {
            Ok(offline) => offline,
            Err(error) => {
                tracing::warn!("open {}: {error:#}", self.path.display());
                None
            }
        }
    }

    /// The directory of the DEM tiles, next to the offline file.
    pub(crate) fn dem_directory(&self) -> PathBuf {
        self.path.with_file_name(dem::DIRECTORY)
    }

    /// Whether a web service may answer for what the offline file lacks.
    pub(crate) fn network_allowed(&self) -> bool {
        self.network == Network::Fallback
    }
}

/// The offline file inside the offline directory.
fn file_in(directory: &Path) -> PathBuf {
    directory.join("osm.sqlite3")
}

/// `glisr data status`: the date of each source, the size, the rows and the coverage.
pub(crate) fn status(paths: &Paths, out: &mut dyn Write) -> anyhow::Result<()> {
    let path = file(paths);
    let Some(offline) = read::Offline::open(&path)? else {
        writeln!(
            out,
            "No offline file at {}. Run `glisr data update` to build it.",
            path.display()
        )?;
        return Ok(());
    };
    let bytes = std::fs::metadata(&path)?.len();
    writeln!(
        out,
        "file      {} ({})",
        path.display(),
        update::megabytes(bytes)
    )?;
    for (key, value) in offline.meta()? {
        if let Some(source) = key.strip_prefix("source.") {
            writeln!(out, "source    {source}  {value}")?;
        }
    }
    let counts = offline.counts()?;
    writeln!(out, "POIs      {}", counts.pois)?;
    writeln!(out, "areas     {}", counts.areas)?;
    writeln!(out, "places    {}", counts.places)?;
    let regions: Vec<&str> = offline.regions().collect();
    writeln!(out, "coverage  {}", regions.join(", "))?;
    Ok(())
}

/// Writes a small offline file for the tests of other modules: the invented `places` and the
/// coverage of one `.poly` text.
#[cfg(test)]
pub(crate) fn write_test_file(paths: &Paths, places: Vec<feature::Place>, poly_text: &str) {
    let path = file(paths);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let connection = schema::create(&path).unwrap();
    for place in places {
        schema::insert(&connection, feature::Record::Place(place)).unwrap();
    }
    schema::insert_coverage(&connection, "test", poly::read(poly_text).unwrap()).unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source(dir: &tempfile::TempDir, network: Network) -> Source {
        let config = OfflineConfig {
            network,
            ..OfflineConfig::default()
        };
        Source::new(&Paths::below(dir.path()), &config)
    }

    #[test]
    fn a_missing_file_opens_as_none() {
        let dir = tempfile::tempdir().unwrap();
        assert!(source(&dir, Network::Fallback).open().is_none());
    }

    #[test]
    fn a_broken_file_opens_as_none() {
        let dir = tempfile::tempdir().unwrap();
        let source = source(&dir, Network::Fallback);
        std::fs::create_dir_all(source.path.parent().unwrap()).unwrap();
        std::fs::write(&source.path, "no database").unwrap();
        assert!(source.open().is_none());
    }

    #[test]
    fn only_the_fallback_allows_the_network() {
        let dir = tempfile::tempdir().unwrap();
        assert!(source(&dir, Network::Fallback).network_allowed());
        assert!(!source(&dir, Network::Never).network_allowed());
    }
}
