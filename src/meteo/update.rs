//! The fetch with its cache files, for the loop of the TUI.

use std::time::Duration;

use crate::{
    http,
    meteo::cache,
    meteo::forecast,
    model::{Forecast, Place, PlaceId},
    paths::Paths,
};

/// One answer for 20 places takes about a second. A slow network gets some room.
const TIMEOUT: Duration = Duration::from_secs(20);

/// The forecasts of `places`. A failed cache write costs only the next start, so it goes to the
/// log.
pub(crate) async fn fetch_and_cache(
    site: &str,
    places: &[Place],
    days: i64,
    paths: &Paths,
) -> anyhow::Result<Vec<(PlaceId, Forecast)>> {
    let client = http::http_client(TIMEOUT)?;
    let forecasts = forecast::fetch(&client, site, places, days).await?;
    for (id, forecast) in &forecasts {
        if let Err(error) = cache::write(paths, id, forecast) {
            tracing::warn!(error = format!("{error:#}"), %id, "write the cache");
        }
    }
    Ok(forecasts)
}
