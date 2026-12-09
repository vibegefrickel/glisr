//! `glisr route regions`: looks up the region of each adventure again at the start of its track,
//! with the rule of the reverse lookup today (the village first). It shows each change, asks
//! `y`, writes a backup of the database and then stores the changes.

use std::io::{BufRead, Write};

use anyhow::Result;

use crate::{
    geo::{local, reverse},
    model::AdventureId,
    store::Store,
    tracks::import::{self, Services},
};

/// One region that changes.
struct Change {
    id: AdventureId,
    name: String,
    old: Option<String>,
    new: String,
}

/// Asks Nominatim for the start of each adventure with a track, one request at a time with
/// `services.pause` between two. A failed lookup keeps its region and names the error.
pub(crate) async fn run(
    services: &Services<'_>,
    store: &Store,
    input: &mut impl BufRead,
    output: &mut impl Write,
) -> Result<()> {
    let mut changes = Vec::new();
    let mut first = true;
    for adventure in store.adventures()? {
        let Some(start) = adventure.plan_track().map(|track| track.stats.start) else {
            continue;
        };
        // The offline file needs no pause, only a web request does.
        let closest = if let Some(answer) =
            local::reverse(services.offline, start.latitude, start.longitude)
        {
            Ok(answer)
        } else {
            if !first {
                tokio::time::sleep(services.pause).await;
            }
            first = false;
            reverse::reverse(
                services.client,
                services.reverse,
                start.latitude,
                start.longitude,
                None,
            )
            .await
        };
        match closest {
            Ok(closest) if adventure.region.as_deref() != Some(closest.name.as_str()) => {
                changes.push(Change {
                    id: adventure.id,
                    name: adventure.name,
                    old: adventure.region,
                    new: closest.name,
                });
            }
            Ok(_) => {}
            Err(error) => writeln!(output, "{}: no region found: {error:#}", adventure.name)?,
        }
    }
    if changes.is_empty() {
        writeln!(output, "All regions are current.")?;
        return Ok(());
    }
    for change in &changes {
        let old = change.old.as_deref().unwrap_or("none");
        writeln!(output, "{}: {old} → {}", change.name, change.new)?;
    }
    let question = format!("Change {} regions?", changes.len());
    if !import::ask(&question, input, output)? {
        writeln!(output, "Nothing changed.")?;
        return Ok(());
    }
    let backup = store.backup("regions")?;
    writeln!(output, "The backup is {}.", backup.display())?;
    let regions: Vec<_> = changes
        .iter()
        .map(|change| (change.id, change.name.as_str(), change.new.as_str()))
        .collect();
    let written = store.set_regions(&regions)?;
    writeln!(output, "Changed {written} regions.")?;
    let skipped = changes.len() - written;
    if skipped > 0 {
        writeln!(output, "Skipped {skipped} adventures that are gone.")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::{
        http::server::{Reply, Server},
        model::{AdventureTarget, TrackDraft, TrackKind},
        paths::Paths,
        tracks::{file, stats},
    };

    const HOPFGARTEN: &str =
        r#"{"address":{"village":"Hopfgarten","city":"Frohburg","state":"Saxony"}}"#;

    /// The adventure "Ridge" with the planned track of a fixture and the region `region`, and
    /// the adventure "Empty" without a track.
    fn store_with(dir: &tempfile::TempDir, region: &str) -> (Store, AdventureId) {
        let store = Store::open(Paths::below(dir.path()).database_file()).unwrap();
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/src/tracks/fixtures/planned.gpx"
        );
        let bytes = std::fs::read(path).unwrap();
        let gpx = file::read(&bytes).unwrap();
        let draft = TrackDraft {
            kind: TrackKind::Planned,
            source: file::source(&gpx),
            file_names: vec!["planned.gpx".to_owned()],
            stats: stats::of_segments(&file::segments(&gpx), false).unwrap(),
            gpx: bytes,
            days: Vec::new(),
            region: Some(region.to_owned()),
            link: None,
        };
        let id = store
            .save_track(&AdventureTarget::New("Ridge".to_owned()), &draft)
            .unwrap();
        store.add_adventure("Empty").unwrap();
        (store, id)
    }

    /// Runs the command against `reply` with the typed `answer`. Returns the output and the
    /// requests of the server.
    async fn run_with(store: &Store, reply: Reply, answer: &str) -> (String, Vec<String>) {
        run_reading(store, reply, &mut answer.as_bytes()).await
    }

    /// Runs the command against `reply` with the answer from `input`.
    async fn run_reading(
        store: &Store,
        reply: Reply,
        input: &mut impl BufRead,
    ) -> (String, Vec<String>) {
        let server = Server::start(vec![("/reverse", reply)]).await;
        let client = crate::http::http_client(Duration::from_secs(5)).unwrap();
        let services = Services {
            client: &client,
            elevation: server.base(),
            reverse: server.base(),
            pause: Duration::ZERO,
            asked_web: std::sync::atomic::AtomicBool::new(false),
            offline: None,
        };
        let mut output = Vec::new();
        run(&services, store, input, &mut output).await.unwrap();
        (String::from_utf8(output).unwrap(), server.requests())
    }

    /// The region of `id`, or the empty text.
    fn region(store: &Store, id: AdventureId) -> String {
        let adventures = store.adventures().unwrap();
        let adventure = adventures.into_iter().find(|adventure| adventure.id == id);
        adventure.unwrap().region.unwrap_or_default()
    }

    fn backups(dir: &tempfile::TempDir) -> usize {
        walk(dir.path())
            .into_iter()
            .filter(|name| name.starts_with("glisr-before-regions-"))
            .count()
    }

    fn walk(path: &std::path::Path) -> Vec<String> {
        std::fs::read_dir(path)
            .unwrap()
            .flatten()
            .flat_map(|entry| {
                if entry.path().is_dir() {
                    walk(&entry.path())
                } else {
                    vec![entry.file_name().to_string_lossy().into_owned()]
                }
            })
            .collect()
    }

    /// Types `y` and first removes the adventure `id`, as the TUI can during the lookups.
    struct RemovesFirst<'a> {
        store: &'a Store,
        id: Option<AdventureId>,
        answer: &'static [u8],
    }

    impl std::io::Read for RemovesFirst<'_> {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            let count = self.fill_buf()?.len().min(buf.len());
            buf[..count].copy_from_slice(&self.answer[..count]);
            self.consume(count);
            Ok(count)
        }
    }

    impl BufRead for RemovesFirst<'_> {
        fn fill_buf(&mut self) -> std::io::Result<&[u8]> {
            if let Some(id) = self.id.take() {
                self.store
                    .remove_adventure(id)
                    .map_err(std::io::Error::other)?;
            }
            Ok(self.answer)
        }

        fn consume(&mut self, amount: usize) {
            self.answer = &self.answer[amount..];
        }
    }

    #[tokio::test]
    async fn an_adventure_that_is_gone_before_the_write_is_skipped() {
        let dir = tempfile::tempdir().unwrap();
        let (store, id) = store_with(&dir, "Grimma");
        let mut input = RemovesFirst {
            store: &store,
            id: Some(id),
            answer: b"y\n",
        };
        let (output, _) = run_reading(&store, Reply::ok(HOPFGARTEN), &mut input).await;
        assert!(output.contains("Changed 0 regions."), "{output}");
        assert!(
            output.contains("Skipped 1 adventures that are gone."),
            "{output}"
        );
    }

    #[tokio::test]
    async fn y_writes_a_backup_and_the_village_of_the_start() {
        let dir = tempfile::tempdir().unwrap();
        let (store, id) = store_with(&dir, "Grimma");
        let (output, requests) = run_with(&store, Reply::ok(HOPFGARTEN), "y\n").await;
        // Only the adventure with a track asks.
        assert_eq!(requests.len(), 1);
        assert!(output.contains("Ridge: Grimma → Hopfgarten"), "{output}");
        assert!(output.contains("Change 1 regions? [y/N]"), "{output}");
        assert!(output.contains("Changed 1 regions."), "{output}");
        assert_eq!(region(&store, id), "Hopfgarten");
        assert_eq!(backups(&dir), 1);
    }

    #[tokio::test]
    async fn another_answer_changes_nothing_and_writes_no_backup() {
        let dir = tempfile::tempdir().unwrap();
        let (store, id) = store_with(&dir, "Grimma");
        let (output, _) = run_with(&store, Reply::ok(HOPFGARTEN), "n\n").await;
        assert!(output.ends_with("Nothing changed.\n"), "{output}");
        assert_eq!(region(&store, id), "Grimma");
        assert_eq!(backups(&dir), 0);
    }

    #[tokio::test]
    async fn a_current_region_or_a_failed_lookup_asks_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let (store, id) = store_with(&dir, "Hopfgarten");
        let (output, _) = run_with(&store, Reply::ok(HOPFGARTEN), "").await;
        assert_eq!(output, "All regions are current.\n");
        let (output, _) = run_with(&store, Reply::status(500), "").await;
        assert!(output.starts_with("Ridge: no region found: "), "{output}");
        assert!(output.ends_with("All regions are current.\n"), "{output}");
        assert_eq!(region(&store, id), "Hopfgarten");
    }
}
