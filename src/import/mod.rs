//! The commands `glisr import`, `glisr export` and `glisr list`. They read and write the
//! lighterpack CSV format and run without the TUI. Each command writes its report to a writer,
//! so a test reads the report and the TUI code never sees stdout.

mod csv;
mod export;
#[cfg(test)]
mod tests;

use std::io::Write;
use std::path::Path;

use anyhow::{Context, Result};

use crate::store::Store;

/// Imports the CSV file as a new list and reports the counts. An error leaves the database as it
/// was, because the store imports in one transaction.
pub(crate) fn import(
    store: &Store,
    file: &Path,
    name: Option<&str>,
    out: &mut impl Write,
) -> Result<()> {
    let text = std::fs::read_to_string(file).with_context(|| format!("read {}", file.display()))?;
    let name = csv::list_name(file, name)?;
    let rows = csv::parse(&text)?;
    let report = store.import_list(&name, &rows)?;
    writeln!(
        out,
        "imported \"{name}\": {} rows in {} categories, {} new items, {} linked",
        report.rows, report.categories, report.new_items, report.linked
    )?;
    Ok(())
}

/// Exports one list, or all lists. clap makes sure that exactly one of `list` and `all` comes, and
/// that `file` comes only with `list`. A single list goes to `file`, or to `out` when `file` is
/// missing.
pub(crate) fn export(
    store: &Store,
    list: Option<&str>,
    file: Option<&Path>,
    all: Option<&Path>,
    out: &mut impl Write,
) -> Result<()> {
    let library = store.load()?;
    if let Some(directory) = all {
        for path in export::write_all(&library, directory)? {
            writeln!(out, "wrote {}", path.display())?;
        }
        return Ok(());
    }
    let query = list.context("name a list, or use --all <dir>")?;
    let text = export::csv_text(export::find_list(&library, query)?, &library)?;
    match file {
        Some(path) => export::write_file(path, &text),
        None => Ok(write!(out, "{text}")?),
    }
}

/// Prints one line per list, so the maintainer sees the names and the weights at a glance.
pub(crate) fn list(store: &Store, out: &mut impl Write) -> Result<()> {
    for line in export::list_lines(&store.load()?) {
        writeln!(out, "{line}")?;
    }
    Ok(())
}
