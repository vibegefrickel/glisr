//! `glisr route export`: writes the stored GPX file of a track again.

use std::{io::Write, path::Path};

use anyhow::{Context, Result};

use super::find_adventure;
use crate::{model::TrackKind, store::Store};

/// Writes the track of `kind` of the adventure `query` to `file`, or to `output` without a file.
pub(crate) fn export(
    store: &Store,
    query: &str,
    kind: TrackKind,
    file: Option<&Path>,
    output: &mut impl Write,
) -> Result<()> {
    let adventures = store.adventures()?;
    let adventure = find_adventure(&adventures, query)?;
    let bytes = store
        .track_file(adventure.id, kind)?
        .with_context(|| format!("\"{}\" has no {} track", adventure.name, kind.key()))?;
    let Some(file) = file else {
        output.write_all(&bytes)?;
        return Ok(());
    };
    tuilibr::files::write_atomic(file, &bytes, None)
        .with_context(|| format!("cannot write {}", file.display()))?;
    writeln!(
        output,
        "Wrote the {} track of \"{}\" to {}",
        kind.key(),
        adventure.name,
        file.display()
    )?;
    Ok(())
}
