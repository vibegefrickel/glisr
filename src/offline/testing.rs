//! An offline file of invented data for the tests of the modules that read it.

use std::path::Path;

use super::{Source, file, poly, schema, update};
use crate::{
    config::{Network, OfflineConfig},
    paths::Paths,
};

const POLY: &str = include_str!("fixtures/example.poly");

/// Writes the offline file at `path` with the invented export of the fixtures, the coverage of
/// `fixtures/example.poly` and the statements of `more`. The result counts the rows.
pub(crate) fn write(path: &Path, more: &str) -> String {
    let connection = schema::create(path).unwrap();
    let export =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("src/offline/fixtures/export.geojsonseq");
    let built = update::read_export(&connection, &export).unwrap();
    schema::insert_coverage(&connection, "example", poly::read(POLY).unwrap()).unwrap();
    connection.execute_batch(more).unwrap();
    built
}

/// The source of an offline file below `root`, written by `write`.
pub(crate) fn source(root: &Path, network: Network) -> Source {
    let paths = Paths::below(root);
    let path = file(&paths);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    write(&path, "");
    Source::new(
        &paths,
        &OfflineConfig {
            network,
            ..OfflineConfig::default()
        },
    )
}
