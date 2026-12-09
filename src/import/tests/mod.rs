//! The tests of the import and the export. Each test opens its own store below a
//! `tempfile::tempdir()`. The gear is invented.

mod export;
mod import;
mod parse;

use std::path::PathBuf;

use tempfile::TempDir;

use crate::model::Library;
use crate::store::Store;

/// The text of the fixture with 12 rows of invented gear.
pub(super) fn fixture() -> String {
    std::fs::read_to_string(fixture_path()).unwrap()
}

/// The path of the fixture file.
pub(super) fn fixture_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/import/fixtures/example.csv")
}

/// A store in a temporary directory. When the value drops, the directory goes away.
pub(super) struct Bench {
    pub(super) directory: TempDir,
    pub(super) store: Store,
}

impl Bench {
    /// Opens a new empty store.
    pub(super) fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let store = Store::open(directory.path().join("glisr.sqlite3")).unwrap();
        Self { directory, store }
    }

    /// Imports the fixture as the list `example`, and gives back the report line.
    pub(super) fn import_fixture(&self) -> String {
        self.import_file(&fixture_path(), None)
    }

    /// Imports a file and gives back the report line.
    pub(super) fn import_file(&self, file: &std::path::Path, name: Option<&str>) -> String {
        let mut out = Vec::new();
        super::import(&self.store, file, name, &mut out).unwrap();
        String::from_utf8(out).unwrap()
    }

    /// Loads the library.
    pub(super) fn library(&self) -> Library {
        self.store.load().unwrap()
    }

    /// Writes a CSV text below the temporary directory and gives back its path.
    pub(super) fn write(&self, file_name: &str, text: &str) -> PathBuf {
        let path = self.directory.path().join(file_name);
        std::fs::write(&path, text).unwrap();
        path
    }
}
