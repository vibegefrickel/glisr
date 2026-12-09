//! `glisr data update`: the download of the extracts, the osmium steps and the build of a new
//! offline file. The steps of later sources plug into `FURTHER_STEPS`.

use std::{
    collections::HashSet,
    ffi::OsStr,
    fs::File,
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    time::Instant,
};

use anyhow::Context;
use jiff::Timestamp;
use rusqlite::Connection;
use tokio::runtime::Runtime;

use super::{
    bfn, dem,
    download::{self, Download},
    feature::{self, Record},
    filter,
    osmium::Osmium,
    poly, schema,
};
use crate::paths::Paths;

/// The osmium and the Geofabrik of an update. A test gives a fake osmium and the test server.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Tools<'a> {
    pub(crate) osmium: Osmium,
    pub(crate) geofabrik: &'a str,
    /// The WFS of the BfN, for the step `bfn`.
    pub(crate) bfn: &'a str,
    /// The tile server of the DEM, for the step `dem`.
    pub(crate) dem: &'a str,
}

/// What a step after the OSM tables gets: the new file inside its transaction, the offline
/// directory, the runtime and the client of the downloads, and the base URLs.
pub(super) struct Environment<'a> {
    pub(super) connection: &'a Connection,
    pub(super) directory: &'a Path,
    pub(super) runtime: &'a Runtime,
    pub(super) client: &'a reqwest::Client,
    pub(super) tools: &'a Tools<'a>,
}

/// A step after the OSM tables: its name and its run on the new offline file inside the offline
/// directory. Its result is the text of its line.
type Step = (&'static str, fn(&Environment<'_>) -> anyhow::Result<String>);

/// The steps after the OSM tables, in their order: the BfN areas (O2b) and the DEM (O2c).
const FURTHER_STEPS: [Step; 2] = [("bfn", bfn::copy), ("dem", dem::download)];

/// The files of one run below the offline directory.
struct Work {
    directory: PathBuf,
    downloads: PathBuf,
}

impl Work {
    /// The file `name` between two steps.
    fn between(&self, name: &str) -> PathBuf {
        self.downloads.join(name)
    }
}

/// Builds the offline file of `regions` and writes one line per step to `out`. A failed update
/// keeps the old file and the downloads.
pub(crate) fn update(
    paths: &Paths,
    regions: &[String],
    tools: &Tools<'_>,
    out: &mut dyn Write,
) -> anyhow::Result<()> {
    step(out, "osmium", || {
        let version = (tools.osmium)(&[OsStr::new("--version")])?;
        Ok(((), version.lines().next().unwrap_or_default().to_owned()))
    })?;
    let directory = paths.offline_dir();
    let work = Work {
        downloads: directory.join("download"),
        directory,
    };
    std::fs::create_dir_all(&work.downloads)
        .with_context(|| format!("create {}", work.downloads.display()))?;
    let runtime = crate::runtime()?;
    let client = download::client()?;
    let downloads = fetch(regions, (&runtime, &client), tools.geofabrik, &work, out)?;
    let filter = work.between("glisr-filter.txt");
    step(out, "filter", || {
        std::fs::write(&filter, filter::expressions())?;
        Ok(((), filter.display().to_string()))
    })?;
    let mut filtered = Vec::new();
    for (region, download) in regions.iter().zip(&downloads) {
        let output = work.between(&format!("{}-glisr.osm.pbf", download::name(region)));
        step(out, &format!("tags-filter {region}"), || {
            let arguments = [
                "tags-filter".as_ref(),
                download.pbf.as_os_str(),
                "-e".as_ref(),
                filter.as_os_str(),
                "-o".as_ref(),
                output.as_os_str(),
                "--overwrite".as_ref(),
            ];
            (tools.osmium)(&arguments)?;
            Ok(((), size(&output)))
        })?;
        filtered.push(output);
    }
    let merged = work.between("glisr-merged.osm.pbf");
    step(out, "merge", || {
        let mut arguments: Vec<&OsStr> = vec!["merge".as_ref()];
        arguments.extend(filtered.iter().map(|path| path.as_os_str()));
        arguments.extend(["-o".as_ref(), merged.as_os_str(), "--overwrite".as_ref()]);
        (tools.osmium)(&arguments)?;
        Ok(((), size(&merged)))
    })?;
    let export = work.between("glisr.geojsonseq");
    step(out, "export", || {
        (tools.osmium)(&[
            "export".as_ref(),
            merged.as_os_str(),
            "-f".as_ref(),
            "geojsonseq".as_ref(),
            "-a".as_ref(),
            "type,id".as_ref(),
            "-o".as_ref(),
            export.as_os_str(),
            "--overwrite".as_ref(),
        ])?;
        Ok(((), size(&export)))
    })?;
    build(
        &work,
        &export,
        regions,
        &downloads,
        (&runtime, &client, tools),
        out,
    )?;
    let mut between = vec![filter, merged, export];
    between.extend(filtered);
    step(out, "clean", || {
        Ok(((), remove(&work, &downloads, between)?))
    })
}

/// Downloads each region and writes one line per region.
fn fetch(
    regions: &[String],
    (runtime, client): (&Runtime, &reqwest::Client),
    base: &str,
    work: &Work,
    out: &mut dyn Write,
) -> anyhow::Result<Vec<Download>> {
    regions
        .iter()
        .map(|region| {
            step(out, &format!("download {region}"), || {
                let download =
                    runtime.block_on(download::fetch(client, base, region, &work.downloads))?;
                let how = if download.kept {
                    "kept, the MD5 matches"
                } else {
                    "downloaded"
                };
                let text = format!("{}, {how}", size(&download.pbf));
                Ok((download, text))
            })
        })
        .collect()
}

/// Writes `osm.sqlite3.new` from the export and the polygons, then renames it.
fn build(
    work: &Work,
    export: &Path,
    regions: &[String],
    downloads: &[Download],
    (runtime, client, tools): (&Runtime, &reqwest::Client, &Tools<'_>),
    out: &mut dyn Write,
) -> anyhow::Result<()> {
    let new = work.directory.join("osm.sqlite3.new");
    if new.exists() {
        std::fs::remove_file(&new).with_context(|| format!("remove {}", new.display()))?;
    }
    let connection = schema::create(&new)?;
    connection.execute_batch("BEGIN")?;
    step(out, "build", || Ok(((), read_export(&connection, export)?)))?;
    step(out, "coverage", || {
        for (region, download) in regions.iter().zip(downloads) {
            let text = std::fs::read_to_string(&download.poly)
                .with_context(|| format!("read {}", download.poly.display()))?;
            let rings =
                poly::read(&text).with_context(|| format!("read {}", download.poly.display()))?;
            schema::insert_coverage(&connection, region, rings)?;
        }
        Ok(((), regions.join(", ")))
    })?;
    let context = Environment {
        connection: &connection,
        directory: &work.directory,
        runtime,
        client,
        tools,
    };
    for (name, run) in FURTHER_STEPS {
        step(out, name, || Ok(((), run(&context)?)))?;
    }
    for (region, download) in regions.iter().zip(downloads) {
        let date = Timestamp::from_second(download.date.as_second())?;
        schema::set_meta(
            &connection,
            &format!("source.osm.{region}"),
            &date.to_string(),
        )?;
    }
    connection.execute_batch("COMMIT")?;
    connection
        .close()
        .map_err(|(_, error)| error)
        .context("close the new offline file")?;
    // The build writes without syncs, so the data must reach the disk before the rename does.
    // On macOS, `sync_all` is `F_FULLFSYNC`.
    File::open(&new)
        .and_then(|written| written.sync_all())
        .with_context(|| format!("sync {}", new.display()))?;
    let file = super::file_in(&work.directory);
    std::fs::rename(&new, &file).with_context(|| format!("rename {}", new.display()))
}

/// Reads the GeoJSON sequence line by line into the tables. `osmium export` writes a closed way
/// twice, as a line and as an area, so the read skips a POI id that came before. The result
/// counts the rows.
pub(super) fn read_export(connection: &Connection, export: &Path) -> anyhow::Result<String> {
    let mut reader = BufReader::with_capacity(
        1 << 20,
        File::open(export).with_context(|| format!("open {}", export.display()))?,
    );
    let mut line = Vec::new();
    let (mut number, mut areas, mut places) = (0, 0, 0);
    let mut pois = HashSet::new();
    while reader.read_until(b'\n', &mut line)? > 0 {
        number += 1;
        let records = feature::records(&line)
            .with_context(|| format!("line {number} of {}", export.display()))?;
        for record in records {
            match &record {
                Record::Poi(poi) if !pois.insert(poi.osm_id.clone()) => continue,
                Record::Poi(_) => {}
                Record::Area(_) => areas += 1,
                Record::Place(_) => places += 1,
            }
            schema::insert(connection, record)?;
        }
        line.clear();
    }
    Ok(format!(
        "{} POIs, {areas} areas, {places} places from {number} features",
        pois.len()
    ))
}

/// Removes the downloads and the files between the steps, each by its path, then the extracts of
/// other regions and the cut downloads that an older run left, then the empty download
/// directory. The result counts the removed files.
fn remove(work: &Work, downloads: &[Download], between: Vec<PathBuf>) -> anyhow::Result<String> {
    let files = downloads
        .iter()
        .flat_map(|download| [download.pbf.clone(), download.poly.clone()])
        .chain(between)
        .chain(leftovers(&work.downloads)?);
    let mut removed = 0;
    for file in files {
        match std::fs::remove_file(&file) {
            Ok(()) => removed += 1,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(error).with_context(|| format!("remove {}", file.display()));
            }
        }
    }
    if let Err(error) = std::fs::remove_dir(&work.downloads) {
        tracing::debug!(%error, "the download directory stays");
    }
    Ok(format!("removed {removed} files"))
}

/// The extracts, the cut downloads and the outlines in `directory` of a region that left the
/// config or of a stopped run, each by its path. Each one has some GB, so none stays behind.
fn leftovers(directory: &Path) -> anyhow::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for entry in std::fs::read_dir(directory)? {
        let path = entry?.path();
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let download = [".osm.pbf", ".osm.pbf.part", ".poly"]
            .iter()
            .any(|end| name.ends_with(end));
        if download && path.is_file() {
            files.push(path);
        }
    }
    Ok(files)
}

/// Runs one step and writes its line with the time that it took.
fn step<T>(
    out: &mut dyn Write,
    name: &str,
    run: impl FnOnce() -> anyhow::Result<(T, String)>,
) -> anyhow::Result<T> {
    let started = Instant::now();
    let (value, text) = run().with_context(|| format!("the step {name}"))?;
    writeln!(
        out,
        "{name}: {text} ({:.1} s)",
        started.elapsed().as_secs_f64()
    )?;
    Ok(value)
}

/// The size of a file in MB, for the lines of the steps.
fn size(path: &Path) -> String {
    std::fs::metadata(path).map_or_else(
        |_| "no file".to_owned(),
        |metadata| megabytes(metadata.len()),
    )
}

/// A byte count in whole MB, or in kB below 1 MB.
pub(super) fn megabytes(bytes: u64) -> String {
    if bytes < 1_000_000 {
        format!("{} kB", bytes.div_ceil(1000))
    } else {
        format!("{} MB", bytes / 1_000_000)
    }
}
