//! One request to Open-Meteo for the forecast of a list of places, and the parse of its answer.

use anyhow::bail;
use jiff::Timestamp;
use serde_json::Value;

use crate::{
    http,
    model::{Dropped, Fetched, Forecast, Place},
};

mod answer;

use answer::Answer;

/// The base URL of the forecast API. The tests use the test server instead.
pub(crate) const BASE_URL: &str = "https://api.open-meteo.com";

const CURRENT: &str = "temperature_2m,apparent_temperature,relative_humidity_2m,weather_code,\
                       is_day,wind_speed_10m,wind_direction_10m,wind_gusts_10m,cloud_cover,\
                       snow_depth,freezing_level_height,precipitation";
const HOURLY: &str = "temperature_2m,precipitation,precipitation_probability,weather_code,\
                      is_day,wind_speed_10m,wind_direction_10m,wind_gusts_10m,snowfall";
const DAILY: &str = "weather_code,temperature_2m_max,temperature_2m_min,precipitation_sum,\
                     precipitation_probability_max,wind_speed_10m_max,wind_direction_10m_dominant,\
                     wind_gusts_10m_max,snowfall_sum,uv_index_max,sunshine_duration,sunrise,sunset";

/// One request fetches all places. `past_days` adds the days before today, for the weather of a
/// past trip, and 0 asks only the forecast. The answers come in the order of `places`. A failure of the
/// request or of the structure of the answer is one error for all places. A place without a
/// usable hour drops out alone and shows in `Fetched::dropped`.
pub(crate) async fn fetch(
    client: &reqwest::Client,
    base: &str,
    places: &[Place],
    forecast_days: i64,
    past_days: i64,
) -> anyhow::Result<Fetched> {
    if places.is_empty() {
        return Ok(Fetched::default());
    }
    let latitudes = join(places, |place| place.latitude);
    let longitudes = join(places, |place| place.longitude);
    let days = forecast_days.to_string();
    let past = past_days.to_string();
    let mut query = vec![
        ("latitude", latitudes.as_str()),
        ("longitude", longitudes.as_str()),
        ("current", CURRENT),
        ("hourly", HOURLY),
        ("daily", DAILY),
        ("timezone", "auto"),
        ("forecast_days", days.as_str()),
    ];
    if past_days > 0 {
        query.push(("past_days", past.as_str()));
    }
    let url = http::url(base, "/v1/forecast", &query)?;
    let value: Value = http::get_json(client, url).await?;
    let labels: Vec<String> = places.iter().map(|place| place.id().to_string()).collect();
    let results = Answer::from_value(value)?.into_forecasts(Timestamp::now(), &labels);
    if results.len() != places.len() {
        bail!(
            "Open-Meteo answered {} forecasts for {} places",
            results.len(),
            places.len()
        );
    }
    Ok(keep_good_places(places, results))
}

/// A place with a bad forecast drops out and goes to the log and to `Fetched::dropped`. The
/// other places keep theirs.
fn keep_good_places(places: &[Place], results: Vec<anyhow::Result<Forecast>>) -> Fetched {
    let mut fetched = Fetched::default();
    for (place, result) in places.iter().zip(results) {
        match result {
            Ok(forecast) => fetched.forecasts.push((place.id(), forecast)),
            Err(error) => {
                tracing::warn!(error = format!("{error:#}"), id = %place.id(), "drop the place");
                fetched.dropped.push(Dropped {
                    id: place.id(),
                    place: place.short_name(),
                    reason: error.root_cause().to_string(),
                });
            }
        }
    }
    fetched
}

/// The coordinates of all places as one comma separated list.
fn join(places: &[Place], degrees: impl Fn(&Place) -> f64) -> String {
    let list: Vec<String> = places
        .iter()
        .map(|place| degrees(place).to_string())
        .collect();
    list.join(",")
}

#[cfg(test)]
mod tests;
