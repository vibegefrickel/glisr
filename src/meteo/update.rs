//! The fetch with its cache files, for the loop of the TUI.

use std::time::Duration;

use crate::{
    http,
    meteo::cache,
    meteo::forecast,
    model::{Fetched, Place},
    paths::Paths,
};

/// One answer for 20 places takes about a second. A slow network gets some room.
pub(super) const TIMEOUT: Duration = Duration::from_secs(20);

/// The forecasts of `places` and the places that dropped out. A failed cache write costs only
/// the next start, so it goes to the log.
pub(crate) async fn fetch_and_cache(
    site: &str,
    places: &[Place],
    days: i64,
    paths: &Paths,
) -> anyhow::Result<Fetched> {
    let client = http::http_client(TIMEOUT)?;
    let fetched = forecast::fetch(&client, site, places, days, 0).await?;
    for (id, forecast) in &fetched.forecasts {
        if let Err(error) = cache::write(paths, id, forecast) {
            tracing::warn!(error = format!("{error:#}"), %id, "write the cache");
        }
    }
    Ok(fetched)
}
