//! The download of the Geofabrik extracts of `glisr data update`. A `.pbf` whose MD5 matches the
//! remote `.md5` stays, so a failed build can run again without a new download.

use std::{
    fs::File,
    io::{Read, Write},
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use anyhow::{Context, bail};
use jiff::Timestamp;
use md5::{Digest, Md5};
use reqwest::header::LAST_MODIFIED;

use crate::http::USER_AGENT;

/// The Geofabrik directory of the regions of `offline.regions`.
pub(crate) const GEOFABRIK: &str = "https://download.geofabrik.de/europe";

/// The extract and the polygon of one region on the disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Download {
    pub(crate) pbf: PathBuf,
    pub(crate) poly: PathBuf,
    /// The MD5 of the `.pbf` on the disk matched, so no download happened.
    pub(crate) kept: bool,
    /// The `Last-Modified` time of the `.pbf`, else the time of its download.
    pub(crate) date: Timestamp,
}

/// Geofabrik names the files of a region by the last part of its path, for example `bayern` of
/// `germany/bayern`.
pub(crate) fn name(region: &str) -> &str {
    region.rsplit('/').next().unwrap_or(region)
}

/// The file names of `region` below `directory`.
fn files(directory: &Path, region: &str) -> (PathBuf, PathBuf) {
    let name = name(region);
    (
        directory.join(format!("{name}-latest.osm.pbf")),
        directory.join(format!("{name}.poly")),
    )
}

/// The client of the downloads. A download of 5 GB takes minutes, so only the connect and each
/// read have a timeout.
pub(crate) fn client() -> anyhow::Result<reqwest::Client> {
    crate::install_tls_provider();
    reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .connect_timeout(Duration::from_secs(30))
        .read_timeout(Duration::from_secs(60))
        .build()
        .context("build the HTTP client")
}

/// Downloads the `.pbf` of `region` unless its MD5 matches, and always its `.poly`.
pub(crate) async fn fetch(
    client: &reqwest::Client,
    base: &str,
    region: &str,
    directory: &Path,
) -> anyhow::Result<Download> {
    let (pbf, poly) = files(directory, region);
    let sum_url = format!("{base}/{region}-latest.osm.pbf.md5");
    let expected = md5_text(&get(client, &sum_url).await?.text().await?)
        .with_context(|| format!("read {sum_url}"))?;
    let kept = pbf.exists() && md5_of(&pbf)? == expected;
    if !kept {
        let url = format!("{base}/{region}-latest.osm.pbf");
        stream(client, &url, &pbf, &expected).await?;
    }
    let poly_url = format!("{base}/{region}.poly");
    let shape = get(client, &poly_url).await?.bytes().await?;
    std::fs::write(&poly, shape).with_context(|| format!("write {}", poly.display()))?;
    let metadata = std::fs::metadata(&pbf)?;
    Ok(Download {
        pbf,
        poly,
        kept,
        date: Timestamp::try_from(metadata.modified()?)?,
    })
}

/// A GET with a 2xx answer.
async fn get(client: &reqwest::Client, url: &str) -> anyhow::Result<reqwest::Response> {
    client
        .get(url)
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .with_context(|| format!("download {url}"))
}

/// The sum of a `.md5` file: 32 hex digits, then the file name.
fn md5_text(text: &str) -> anyhow::Result<String> {
    let sum = text.split_whitespace().next().unwrap_or_default();
    if sum.len() != 32 || !sum.chars().all(|digit| digit.is_ascii_hexdigit()) {
        bail!("no MD5 sum");
    }
    Ok(sum.to_ascii_lowercase())
}

/// The MD5 of a file, read in chunks of 1 MiB.
fn md5_of(path: &Path) -> anyhow::Result<String> {
    let mut file = File::open(path).with_context(|| format!("open {}", path.display()))?;
    let mut hasher = Md5::new();
    let mut buffer = vec![0; 1 << 20];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            return Ok(hex(&hasher.finalize()));
        }
        hasher.update(&buffer[..read]);
    }
}

/// The lower-case hex text of the bytes of a sum.
pub(crate) fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    bytes
        .iter()
        .flat_map(|byte| {
            [
                DIGITS[usize::from(byte >> 4)],
                DIGITS[usize::from(byte & 0xF)],
            ]
        })
        .map(char::from)
        .collect()
}

/// Writes the body chunk by chunk into `file` and makes sure that its MD5 is `expected`.
async fn write_checked(
    response: &mut reqwest::Response,
    file: &mut File,
    (url, part): (&str, &Path),
    expected: &str,
) -> anyhow::Result<()> {
    let mut hasher = Md5::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .with_context(|| format!("download {url}"))?
    {
        hasher.update(&chunk);
        file.write_all(&chunk)
            .with_context(|| format!("write {}", part.display()))?;
    }
    let sum = hex(&hasher.finalize());
    if sum != expected {
        bail!("the MD5 of {url} is {sum}, but Geofabrik gives {expected}");
    }
    Ok(())
}

/// Writes the body of `url` to `<pbf>.part` chunk by chunk, checks its MD5 and renames it to
/// `pbf`. The file gets the `Last-Modified` time of the answer.
async fn stream(
    client: &reqwest::Client,
    url: &str,
    pbf: &Path,
    expected: &str,
) -> anyhow::Result<()> {
    let mut response = get(client, url).await?;
    let modified = response
        .headers()
        .get(LAST_MODIFIED)
        .and_then(|value| value.to_str().ok())
        .and_then(|text| jiff::fmt::rfc2822::parse(text).ok())
        .and_then(|zoned| u64::try_from(zoned.timestamp().as_second()).ok())
        .map(|seconds| SystemTime::UNIX_EPOCH + Duration::from_secs(seconds));
    let part = pbf.with_extension("pbf.part");
    let mut file = File::create(&part).with_context(|| format!("create {}", part.display()))?;
    // A cut download or a wrong sum removes the part, so no file of some GB stays behind, also
    // after its region left the config.
    if let Err(error) = write_checked(&mut response, &mut file, (url, &part), expected).await {
        drop(file);
        if let Err(removal) = std::fs::remove_file(&part) {
            tracing::warn!(error = %removal, path = %part.display(), "remove a cut download");
        }
        return Err(error);
    }
    if let Some(modified) = modified {
        file.set_modified(modified)?;
    }
    drop(file);
    std::fs::rename(&part, pbf).with_context(|| format!("rename {}", part.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::server::{Reply, Server};

    const BODY: &[u8] = b"an invented extract";
    const POLY: &str = "example\n1\n0 0\n1 0\n1 1\nEND\nEND\n";

    fn sum() -> String {
        hex(&Md5::digest(BODY))
    }

    /// The routes of Geofabrik with a redirect to a mirror, as the real service answers.
    fn routes(sum: &str) -> Vec<(&'static str, Reply)> {
        vec![
            (
                "/europe/example-latest.osm.pbf.md5",
                Reply::ok(format!("{sum}  example-latest.osm.pbf\n")),
            ),
            (
                "/europe/example-latest.osm.pbf",
                Reply::status(301).header("Location", "/mirror/example-latest.osm.pbf"),
            ),
            (
                "/mirror/example-latest.osm.pbf",
                Reply::ok(BODY).header("Last-Modified", "Tue, 08 Dec 2026 00:13:57 GMT"),
            ),
            ("/europe/example.poly", Reply::ok(POLY)),
        ]
    }

    #[tokio::test]
    async fn a_new_extract_streams_to_the_disk_with_its_date_and_its_polygon() {
        let server = Server::start(routes(&sum())).await;
        let dir = tempfile::tempdir().unwrap();
        let base = format!("{}/europe", server.base());
        let download = fetch(&client().unwrap(), &base, "example", dir.path())
            .await
            .unwrap();
        assert!(!download.kept);
        assert_eq!(std::fs::metadata(&download.pbf).unwrap().len(), 19);
        assert_eq!(download.date.to_string(), "2026-12-08T00:13:57Z");
        assert_eq!(std::fs::read(&download.pbf).unwrap(), BODY);
        assert_eq!(std::fs::read_to_string(&download.poly).unwrap(), POLY);
        assert!(!dir.path().join("example-latest.osm.pbf.part").exists());
        assert_eq!(
            server.requests(),
            [
                "/europe/example-latest.osm.pbf.md5",
                "/europe/example-latest.osm.pbf",
                "/mirror/example-latest.osm.pbf",
                "/europe/example.poly"
            ]
        );
        assert!(server.heads()[0].contains(&format!("user-agent: {}", USER_AGENT.to_lowercase())));
    }

    #[tokio::test]
    async fn an_extract_with_the_remote_sum_stays_without_a_download() {
        let server = Server::start(routes(&sum().to_uppercase())).await;
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("example-latest.osm.pbf"), BODY).unwrap();
        let base = format!("{}/europe", server.base());
        let download = fetch(&client().unwrap(), &base, "example", dir.path())
            .await
            .unwrap();
        assert!(download.kept);
        assert_eq!(
            server.requests(),
            ["/europe/example-latest.osm.pbf.md5", "/europe/example.poly"]
        );
    }

    #[tokio::test]
    async fn a_download_with_another_sum_leaves_no_file() {
        let other = "0123456789abcdef0123456789abcdef";
        let server = Server::start(routes(other)).await;
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("example-latest.osm.pbf"), "an old extract").unwrap();
        let base = format!("{}/europe", server.base());
        let error = fetch(&client().unwrap(), &base, "example", dir.path())
            .await
            .unwrap_err();
        assert!(
            error.to_string().ends_with(&format!(
                "/europe/example-latest.osm.pbf is {}, but Geofabrik gives {other}",
                sum()
            )),
            "{error}"
        );
        assert!(!dir.path().join("example-latest.osm.pbf.part").exists());
        assert_eq!(
            std::fs::read_to_string(dir.path().join("example-latest.osm.pbf")).unwrap(),
            "an old extract"
        );
    }

    #[tokio::test]
    async fn a_cut_download_leaves_no_part_file() {
        let mut routes = routes(&sum());
        routes[2].1 = Reply::ok(BODY).cut_after(5);
        let server = Server::start(routes).await;
        let dir = tempfile::tempdir().unwrap();
        let base = format!("{}/europe", server.base());
        fetch(&client().unwrap(), &base, "example", dir.path())
            .await
            .unwrap_err();
        assert!(!dir.path().join("example-latest.osm.pbf.part").exists());
        assert!(!dir.path().join("example-latest.osm.pbf").exists());
    }

    #[tokio::test]
    async fn a_missing_or_broken_sum_is_an_error() {
        let server = Server::start(vec![("/europe/broken", Reply::ok("<html>"))]).await;
        let dir = tempfile::tempdir().unwrap();
        let base = format!("{}/europe", server.base());
        let error = fetch(&client().unwrap(), &base, "example", dir.path())
            .await
            .unwrap_err();
        assert!(
            format!("{error:#}").contains("example-latest.osm.pbf.md5"),
            "{error:#}"
        );
        let error = fetch(&client().unwrap(), &base, "broken", dir.path())
            .await
            .unwrap_err();
        assert!(format!("{error:#}").ends_with("no MD5 sum"), "{error:#}");
    }

    #[test]
    fn a_region_below_a_country_takes_its_last_name() {
        let (pbf, poly) = files(Path::new("/d"), "germany/bayern");
        assert_eq!(pbf, Path::new("/d/bayern-latest.osm.pbf"));
        assert_eq!(poly, Path::new("/d/bayern.poly"));
    }
}
