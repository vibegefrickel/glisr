//! The texts of the header rows, as parts that a narrow pane drops from the end.

use jiff::Timestamp;

use super::{
    Row,
    sun::{moon_glyph, sun_parts},
};
use crate::{
    meteo::codes::condition,
    model::{Current, Day, Forecast, Place},
    tui::weather::{draw::weather::place_title, format},
};

/// The 4 rows beside the picture box: the place, the current weather, the values of today and
/// the sun row. The 1st row starts with the bold title.
pub(super) fn full_rows(place: &Place, forecast: &Forecast, now: Timestamp) -> [Row; 4] {
    [
        Row {
            bold_first: true,
            ..Row::plain(place_parts(place, forecast, now))
        },
        Row::plain(current_parts(forecast)),
        Row::plain(today_parts(forecast, now)),
        Row {
            short_last: Some(moon_glyph(now)),
            ..Row::plain(sun_parts(place, &format::zone(forecast), now))
        },
    ]
}

/// The one row of a small pane: the condition, the temperature, the rain of today, the wind and
/// the age of the forecast. Before the first forecast, the coordinates and a note.
pub(super) fn short_row(place: &Place, forecast: Option<&Forecast>, now: Timestamp) -> Row {
    let coordinates = format::hemispheres(place.latitude, place.longitude);
    let Some(forecast) = forecast else {
        return Row::plain(vec![coordinates, "no forecast yet".to_owned()]);
    };
    let current = &forecast.current;
    let mut parts = condition_and_temperature(current);
    parts.extend(today(forecast, now).map(format::header_rain));
    parts.extend(format::current_wind(current, true));
    parts.push(updated(forecast, now));
    Row::plain(parts)
}

/// The text of the condition and the temperature. A missing value leaves out its part.
fn condition_and_temperature(current: &Current) -> Vec<String> {
    let text = current
        .weather_code
        .map(|code| condition(code).text.to_owned());
    text.into_iter()
        .chain(format::current_temperature(current.temperature))
        .collect()
}

/// `Slight rain · +11°C · feels like +8°C · ↙ 15—40 km/h · 78% humidity · 90% clouds`.
/// The wind comes before the humidity, so a pane of 120 columns keeps it.
fn current_parts(forecast: &Forecast) -> Vec<String> {
    let current = &forecast.current;
    let mut parts = condition_and_temperature(current);
    parts.extend(
        format::current_temperature(current.felt_temperature)
            .map(|felt| format!("feels like {felt}")),
    );
    parts.extend(format::current_wind(current, true));
    parts.extend(
        current
            .humidity
            .map(|humidity| format!("{humidity}% humidity")),
    );
    parts.extend(current.cloud_cover.map(|cover| format!("{cover}% clouds")));
    parts
}

/// `★ Leipzig, Saxony · Germany · 51.34°N 12.37°E · 111 m · updated 4 minutes ago`.
fn place_parts(place: &Place, forecast: &Forecast, now: Timestamp) -> Vec<String> {
    vec![
        place_title(place),
        format::hemispheres(place.latitude, place.longitude),
        format!("{:.0} m", forecast.elevation),
        updated(forecast, now),
    ]
}

/// `3.6 mm 82% · 2.6 cm snow · snow depth 12 cm · UV 5 · 6.2 h sun · 0 °C at 1400 m`. The snow
/// parts show only with snow.
fn today_parts(forecast: &Forecast, now: Timestamp) -> Vec<String> {
    let current = &forecast.current;
    let mut parts = Vec::with_capacity(6);
    let day = today(forecast, now);
    parts.extend(day.map(format::header_rain));
    if let Some(day) = day
        && let Some(snow) = day.snowfall_sum.filter(|&snow| format::has_snow(snow))
    {
        parts.push(format::snowfall(snow));
    }
    if let Some(depth) = current
        .snow_depth
        .filter(|&depth| format::has_snow_depth(depth))
    {
        parts.push(format::snow_depth(depth));
    }
    parts.extend(day.and_then(|day| day.uv_index_max).map(format::uv_index));
    parts.extend(
        day.and_then(|day| day.sunshine_duration)
            .map(format::sunshine),
    );
    parts.extend(current.freezing_level.map(format::freezing_level));
    parts
}

/// The day of `now` in the zone of the place, if the forecast has it.
fn today(forecast: &Forecast, now: Timestamp) -> Option<&Day> {
    forecast.days.get(format::today_index(forecast, now))
}

/// The age of the forecast: `updated 4 minutes ago`.
fn updated(forecast: &Forecast, now: Timestamp) -> String {
    format!("updated {}", format::age(forecast.fetched_at, now))
}
