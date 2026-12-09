//! The first step of the import: the read of the GPX file and the fill of its missing
//! elevations from Open-Meteo.

use std::{io::Write, path::Path, sync::atomic::Ordering};

use anyhow::{Context, Result};
use gpx::Gpx;

use super::{Prepared, Services};
use crate::tracks::{elevation, file};

/// Reads the file and fills its missing elevations. The notes of the fill go to `output`. The
/// Routes tab runs this step in a task, because it asks Open-Meteo.
pub(crate) async fn load(
    services: &Services<'_>,
    file: &Path,
    output: &mut impl Write,
) -> Result<Prepared> {
    let path = file.display();
    let bytes = std::fs::read(file).with_context(|| format!("cannot read {path}"))?;
    let mut gpx = file::read(&bytes).with_context(|| format!("cannot import {path}"))?;
    let bytes = fill_elevations(services, &mut gpx, bytes, output).await?;
    Ok(Prepared {
        link: file::outdooractive_link(&gpx),
        gpx,
        bytes,
        file_names: vec![file_name(file)],
        note: None,
    })
}

/// The name of the file without its folder, for the list of imported files.
pub(super) fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// Asks Open-Meteo for the points without an elevation. If the request fails, the import goes on
/// without them, and the stats count no climb for these points.
async fn fill_elevations(
    services: &Services<'_>,
    gpx: &mut Gpx,
    bytes: Vec<u8>,
    output: &mut impl Write,
) -> Result<Vec<u8>> {
    let missing = file::missing_elevations(gpx);
    if missing.is_empty() {
        return Ok(bytes);
    }
    // shortcut: a fill counts as a request to Open-Meteo, also when the DEM gives each value.
    // Let `elevation::elevations` report its requests when the pause between files matters.
    services.asked_web.store(true, Ordering::Relaxed);
    let (values, failure) = elevation::elevations(
        services.client,
        services.elevation,
        &missing,
        &elevation::WAITS,
        services.offline,
    )
    .await;
    let found = values.iter().flatten().count();
    if found > 0 {
        file::fill_elevations(gpx, &values);
        tracing::info!(points = found, "filled the missing elevations");
        writeln!(output, "Filled {found} missing elevations.")?;
    }
    if let Some(error) = failure {
        tracing::warn!(error = format!("{error:#}"), "fill the missing elevations");
        writeln!(
            output,
            "{} points have no elevation, and Open-Meteo did not answer: {error:#}",
            missing.len() - found
        )?;
    }
    if found > 0 {
        file::write(gpx)
    } else {
        Ok(bytes)
    }
}
