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
pub(crate) mod shape;
pub(crate) mod states;
#[cfg(test)]
pub(crate) mod testing;
pub(crate) mod update;

use std::{
    io::Write,
    path::{Path, PathBuf},
};

pub(crate) use download::GEOFABRIK;

use crate::paths::Paths;

/// The offline file of `paths`.
pub(crate) fn file(paths: &Paths) -> PathBuf {
    file_in(&paths.offline_dir())
}

/// Where the offline file is. The web answers what the file lacks. Tasks take a copy.
#[derive(Debug, Clone)]
pub(crate) struct Source {
    path: PathBuf,
}

impl Source {
    /// Keeps the path, so a task needs no `Paths`.
    pub(crate) fn new(paths: &Paths) -> Self {
        Self { path: file(paths) }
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

    /// The dates of the data in the file for the sources page. A missing file has none.
    pub(crate) fn dates(&self) -> Dates {
        let meta = self
            .open()
            .and_then(|file| file.meta().ok())
            .unwrap_or_default();
        let day = |value: &String| value.get(..10).unwrap_or(value).to_owned();
        Dates {
            osm: meta
                .iter()
                .filter(|(key, _)| key.starts_with("source.osm."))
                .map(|(_, value)| day(value))
                .min(),
            bfn: meta
                .iter()
                .find(|(key, _)| key == bfn::META_KEY)
                .map(|(_, value)| day(value)),
        }
    }
}

/// The days of the offline data, `YYYY-MM-DD`: the oldest OSM extract and the BfN copy.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Dates {
    pub(crate) osm: Option<String>,
    pub(crate) bfn: Option<String>,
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

    fn source(dir: &tempfile::TempDir) -> Source {
        Source::new(&Paths::below(dir.path()))
    }

    #[test]
    fn a_missing_file_opens_as_none() {
        let dir = tempfile::tempdir().unwrap();
        assert!(source(&dir).open().is_none());
    }

    #[test]
    fn a_broken_file_opens_as_none() {
        let dir = tempfile::tempdir().unwrap();
        let source = source(&dir);
        std::fs::create_dir_all(source.path.parent().unwrap()).unwrap();
        std::fs::write(&source.path, "no database").unwrap();
        assert!(source.open().is_none());
    }

    #[test]
    fn the_dates_give_the_oldest_extract_and_the_bfn_copy() {
        let dir = tempfile::tempdir().unwrap();
        let source = source(&dir);
        assert_eq!(source.dates(), Dates::default());
        std::fs::create_dir_all(source.path.parent().unwrap()).unwrap();
        testing::write(
            &source.path,
            "INSERT INTO meta VALUES ('source.osm.germany', '2026-12-07T08:00:00Z');
             INSERT INTO meta VALUES ('source.osm.czech-republic', '2026-12-05T21:00:00Z');
             INSERT INTO meta VALUES ('source.bfn', '2026-12-08T10:11:12.5Z');",
        );
        assert_eq!(
            source.dates(),
            Dates {
                osm: Some("2026-12-05".to_owned()),
                bfn: Some("2026-12-08".to_owned()),
            }
        );
    }
}
