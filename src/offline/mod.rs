//! The offline copy of the OSM data for the Routes tab: the POIs, the protected areas, the places
//! and the coverage of the regions of `offline.regions`, in the SQLite file
//! `<data dir>/offline/osm.sqlite3`. `glisr data update` builds it with osmium-tool, and
//! `glisr data status` describes it. Only this module opens the file.

pub(crate) mod download;
pub(crate) mod feature;
mod filter;
pub(crate) mod osmium;
mod poly;
pub(crate) mod read;
mod schema;
mod shape;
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
