//! The download of the Copernicus DEM tiles for the offline file. Milestone O2c fills it.

use super::update::Environment;

/// The tiles of the Copernicus DEM on AWS.
pub(crate) const BASE_URL: &str = "https://copernicus-dem-90m.s3.amazonaws.com";

/// Writes nothing yet, so O2c can fill this module alone.
#[expect(clippy::unnecessary_wraps, reason = "O2c writes the step and can fail")]
pub(super) fn download(_context: &Environment<'_>) -> anyhow::Result<String> {
    Ok("not yet".to_owned())
}
