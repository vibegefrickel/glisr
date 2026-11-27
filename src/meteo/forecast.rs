//! One request to Open-Meteo for the forecast of a list of places, and the parse of its answer.

use anyhow::{Context, bail};
use jiff::{
    Timestamp,
    civil::{Date, DateTime},
};
use serde::Deserialize;
use serde_json::Value;

use crate::{
    http,
    model::{Current, Day, Dropped, Fetched, Forecast, Hour, Place},
};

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

/// One request fetches all places. The answers come in the order of `places`. A failure of the
/// request or of the structure of the answer is one error for all places. A place without a
/// usable hour drops out alone and shows in `Fetched::dropped`.
pub(crate) async fn fetch(
    client: &reqwest::Client,
    base: &str,
    places: &[Place],
    forecast_days: i64,
) -> anyhow::Result<Fetched> {
    if places.is_empty() {
        return Ok(Fetched::default());
    }
    let latitudes = join(places, |place| place.latitude);
    let longitudes = join(places, |place| place.longitude);
    let days = forecast_days.to_string();
    let url = http::url(
        base,
        "/v1/forecast",
        &[
            ("latitude", &latitudes),
            ("longitude", &longitudes),
            ("current", CURRENT),
            ("hourly", HOURLY),
            ("daily", DAILY),
            ("timezone", "auto"),
            ("forecast_days", &days),
        ],
    )?;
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

/// The answer for one place is an object, and for several places an array of objects.
#[derive(Debug)]
enum Answer {
    Many(Vec<RawForecast>),
    One(Box<RawForecast>),
}

impl Answer {
    /// Reads from a `Value`, not through an untagged enum, so that the error names the field
    /// that is missing or wrong.
    fn from_value(value: Value) -> anyhow::Result<Self> {
        if value.is_array() {
            Ok(Self::Many(Vec::<RawForecast>::deserialize(value)?))
        } else {
            Ok(Self::One(Box::new(RawForecast::deserialize(value)?)))
        }
    }

    /// One result for each place of the answer, so that one bad place does not fail the others.
    /// `labels` name the places in the log.
    fn into_forecasts(
        self,
        fetched_at: Timestamp,
        labels: &[String],
    ) -> Vec<anyhow::Result<Forecast>> {
        let raw = match self {
            Self::Many(many) => many,
            Self::One(one) => vec![*one],
        };
        raw.into_iter()
            .enumerate()
            .map(|(index, forecast)| {
                let label = labels.get(index).map_or("unknown place", String::as_str);
                forecast
                    .into_forecast(fetched_at, label)
                    .with_context(|| format!("forecast {} of the answer", index + 1))
            })
            .collect()
    }
}

#[derive(Debug, Deserialize)]
struct RawForecast {
    utc_offset_seconds: i32,
    timezone: String,
    elevation: f64,
    current: RawCurrent,
    hourly: RawHourly,
    daily: RawDaily,
}

/// Open-Meteo can send `null` for each value. `current` then takes the value of the hour.
#[derive(Debug, Deserialize)]
struct RawCurrent {
    time: DateTime,
    temperature_2m: Option<f64>,
    apparent_temperature: Option<f64>,
    relative_humidity_2m: Option<u8>,
    weather_code: Option<u8>,
    is_day: Option<u8>,
    wind_speed_10m: Option<f64>,
    wind_direction_10m: Option<u16>,
    wind_gusts_10m: Option<f64>,
    cloud_cover: Option<u8>,
    /// In metres.
    snow_depth: Option<f64>,
    freezing_level_height: Option<f64>,
    precipitation: Option<f64>,
}

/// Each column has one row for each hour. Open-Meteo can send `null` for a value. A column
/// with `serde(default)` is optional, so its absence never fails the fetch.
#[derive(Debug, Deserialize)]
struct RawHourly {
    time: Vec<DateTime>,
    temperature_2m: Vec<Option<f64>>,
    precipitation: Vec<Option<f64>>,
    precipitation_probability: Vec<Option<u8>>,
    weather_code: Vec<Option<u8>>,
    is_day: Vec<Option<u8>>,
    wind_speed_10m: Vec<Option<f64>>,
    wind_direction_10m: Vec<Option<u16>>,
    #[serde(default)]
    wind_gusts_10m: Vec<Option<f64>>,
    #[serde(default)]
    snowfall: Vec<Option<f64>>,
}

/// `sunrise` and `sunset` stay text, because Open-Meteo has no value in the polar night.
#[derive(Debug, Deserialize)]
struct RawDaily {
    time: Vec<Date>,
    weather_code: Vec<Option<u8>>,
    temperature_2m_max: Vec<Option<f64>>,
    temperature_2m_min: Vec<Option<f64>>,
    precipitation_sum: Vec<Option<f64>>,
    precipitation_probability_max: Vec<Option<u8>>,
    wind_speed_10m_max: Vec<Option<f64>>,
    wind_direction_10m_dominant: Vec<Option<u16>>,
    #[serde(default)]
    wind_gusts_10m_max: Vec<Option<f64>>,
    #[serde(default)]
    snowfall_sum: Vec<Option<f64>>,
    #[serde(default)]
    uv_index_max: Vec<Option<f64>>,
    #[serde(default)]
    sunshine_duration: Vec<Option<f64>>,
    sunrise: Vec<Option<String>>,
    sunset: Vec<Option<String>>,
}

/// The value of a column at a row. A missing value is an error that names the column.
fn required<T: Copy>(column: &[Option<T>], row: usize, name: &str) -> anyhow::Result<T> {
    column
        .get(row)
        .copied()
        .flatten()
        .with_context(|| format!("{name} has no value in row {row}"))
}

/// The value of a column at a row, or `None` where Open-Meteo has no value.
fn optional<T: Copy>(column: &[Option<T>], row: usize) -> Option<T> {
    column.get(row).copied().flatten()
}

/// A sunrise or a sunset. No text or an empty text means that the sun does not rise or set.
fn sun_time(column: &[Option<String>], row: usize, name: &str) -> anyhow::Result<Option<DateTime>> {
    match column.get(row).and_then(Option::as_deref) {
        None | Some("") => Ok(None),
        Some(text) => text
            .parse()
            .map(Some)
            .with_context(|| format!("{name} in row {row} is not a time: {text}")),
    }
}

/// The value of the current block, else the value of the hourly row of the current hour.
fn or_hour<T: Copy>(value: Option<T>, column: &[Option<T>], row: Option<usize>) -> Option<T> {
    value.or_else(|| row.and_then(|row| optional(column, row)))
}

impl RawCurrent {
    /// A `null` loses only its value. The row of the current hour in `hourly` can stand in for
    /// it. The humidity, the felt temperature and the snow values have no hourly column.
    fn into_current(self, hourly: &RawHourly) -> Current {
        let hour = self.time.date().at(self.time.hour(), 0, 0, 0);
        let row = hourly.time.iter().position(|&time| time == hour);
        Current {
            time: self.time,
            temperature: or_hour(self.temperature_2m, &hourly.temperature_2m, row),
            felt_temperature: self.apparent_temperature,
            humidity: self.relative_humidity_2m,
            weather_code: or_hour(self.weather_code, &hourly.weather_code, row),
            is_day: or_hour(self.is_day, &hourly.is_day, row).map(|flag| flag != 0),
            wind_speed: or_hour(self.wind_speed_10m, &hourly.wind_speed_10m, row),
            wind_direction: or_hour(self.wind_direction_10m, &hourly.wind_direction_10m, row),
            wind_gusts: or_hour(self.wind_gusts_10m, &hourly.wind_gusts_10m, row),
            cloud_cover: self.cloud_cover,
            snow_depth: self.snow_depth.map(|metres| metres * 100.0),
            freezing_level: self.freezing_level_height,
            precipitation: or_hour(self.precipitation, &hourly.precipitation, row),
        }
    }
}

impl RawForecast {
    fn into_forecast(self, fetched_at: Timestamp, place: &str) -> anyhow::Result<Forecast> {
        let current = self.current.into_current(&self.hourly);
        Ok(Forecast {
            timezone: self.timezone,
            utc_offset_seconds: self.utc_offset_seconds,
            elevation: self.elevation,
            fetched_at,
            current,
            days: days(&self.hourly, &self.daily, place)?,
        })
    }
}

/// Each day takes the hours with its date. The hours come in order, so one pass is enough. An
/// hour or a day with a `null` in a required column drops out. A place with no day left is an
/// error that names the first drop.
fn days(hourly: &RawHourly, daily: &RawDaily, place: &str) -> anyhow::Result<Vec<Day>> {
    let mut rows = (0..hourly.time.len()).peekable();
    let mut days = Vec::with_capacity(daily.time.len());
    let mut first_drop: Option<String> = None;
    for (row, &date) in daily.time.iter().enumerate() {
        let day_rows: Vec<usize> =
            std::iter::from_fn(|| rows.next_if(|&hour_row| hourly.time[hour_row].date() == date))
                .collect();
        if day_rows.is_empty() {
            bail!("the day {date} has no hours");
        }
        let mut hours = Vec::with_capacity(day_rows.len());
        for hour_row in day_rows {
            match required_hour(hourly, hour_row) {
                Ok(hour) => hours.push(hour),
                Err(error) => {
                    let time = hourly.time[hour_row];
                    tracing::debug!(place, %time, error = format!("{error:#}"), "drop an hour");
                    first_drop.get_or_insert_with(|| format!("{error:#}"));
                }
            }
        }
        if hours.is_empty() {
            tracing::debug!(place, %date, "drop a day without a usable hour");
            continue;
        }
        match required_day(daily, row, date, hours) {
            Ok(day) => days.push(with_optional_columns(day, daily, row)?),
            Err(error) => {
                tracing::debug!(place, %date, error = format!("{error:#}"), "drop a day");
                first_drop.get_or_insert_with(|| format!("{error:#}"));
            }
        }
    }
    if days.is_empty() {
        let first = first_drop.unwrap_or_else(|| "no value".to_owned());
        bail!("no day with a usable hour is left, first drop: {first}");
    }
    Ok(days)
}

fn required_hour(hourly: &RawHourly, row: usize) -> anyhow::Result<Hour> {
    Ok(Hour {
        time: hourly.time[row],
        temperature: required(&hourly.temperature_2m, row, "hourly temperature_2m")?,
        precipitation: required(&hourly.precipitation, row, "hourly precipitation")?,
        precipitation_probability: optional(&hourly.precipitation_probability, row),
        weather_code: required(&hourly.weather_code, row, "hourly weather_code")?,
        is_day: required(&hourly.is_day, row, "hourly is_day")? != 0,
        wind_speed: required(&hourly.wind_speed_10m, row, "hourly wind_speed_10m")?,
        wind_direction: required(&hourly.wind_direction_10m, row, "hourly wind_direction_10m")?,
        wind_gusts: optional(&hourly.wind_gusts_10m, row),
        snowfall: optional(&hourly.snowfall, row),
    })
}

/// The optional columns and the sun times of a day. A bad sun time is an error.
fn with_optional_columns(day: Day, daily: &RawDaily, row: usize) -> anyhow::Result<Day> {
    Ok(Day {
        precipitation_probability_max: optional(&daily.precipitation_probability_max, row),
        wind_gusts_max: optional(&daily.wind_gusts_10m_max, row),
        snowfall_sum: optional(&daily.snowfall_sum, row),
        uv_index_max: optional(&daily.uv_index_max, row),
        sunshine_duration: optional(&daily.sunshine_duration, row),
        sunrise: sun_time(&daily.sunrise, row, "daily sunrise")?,
        sunset: sun_time(&daily.sunset, row, "daily sunset")?,
        ..day
    })
}

/// The day with its required columns. The optional fields stay empty here.
fn required_day(daily: &RawDaily, row: usize, date: Date, hours: Vec<Hour>) -> anyhow::Result<Day> {
    Ok(Day {
        date,
        hours,
        weather_code: required(&daily.weather_code, row, "daily weather_code")?,
        temperature_max: required(&daily.temperature_2m_max, row, "daily temperature_2m_max")?,
        temperature_min: required(&daily.temperature_2m_min, row, "daily temperature_2m_min")?,
        precipitation_sum: required(&daily.precipitation_sum, row, "daily precipitation_sum")?,
        precipitation_probability_max: None,
        wind_speed_max: required(&daily.wind_speed_10m_max, row, "daily wind_speed_10m_max")?,
        wind_direction_dominant: required(
            &daily.wind_direction_10m_dominant,
            row,
            "daily wind_direction_10m_dominant",
        )?,
        wind_gusts_max: None,
        snowfall_sum: None,
        uv_index_max: None,
        sunshine_duration: None,
        sunrise: None,
        sunset: None,
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::http::server::{Reply, Server};

    const LEIPZIG: &str = include_str!("fixtures/leipzig.json");
    const LEIPZIG_LISBOA: &str = include_str!("fixtures/leipzig_lisboa.json");

    fn fetched_at() -> Timestamp {
        "2026-11-19T14:50:00Z".parse().unwrap()
    }

    fn parse(text: &str) -> anyhow::Result<Vec<Forecast>> {
        Answer::from_value(serde_json::from_str(text)?)?
            .into_forecasts(fetched_at(), &[])
            .into_iter()
            .collect()
    }

    fn place(latitude: f64, longitude: f64) -> Place {
        Place::at(latitude, longitude)
    }

    fn leipzig_and_lisboa() -> Vec<Place> {
        vec![place(51.34, 12.37), place(38.72, -9.14)]
    }

    /// The one-place fixture with a change, parsed.
    fn changed(change: impl FnOnce(&mut Value)) -> anyhow::Result<Vec<Forecast>> {
        let mut value: Value = serde_json::from_str(LEIPZIG)?;
        change(&mut value);
        parse(&value.to_string())
    }

    fn assert_twelve_full_days(forecast: &Forecast) {
        assert_eq!(forecast.days.len(), 12);
        for day in &forecast.days {
            assert_eq!(day.hours.len(), 24, "{}", day.date);
            assert!(day.hours.iter().all(|hour| hour.time.date() == day.date));
            assert_eq!(day.hours[0].time.hour(), 0);
            assert_eq!(day.hours[23].time.hour(), 23);
        }
    }

    #[test]
    fn the_base_url_is_the_forecast_api() {
        assert_eq!(BASE_URL, "https://api.open-meteo.com");
    }

    #[test]
    fn the_fixture_of_one_place_is_an_object_and_parses() {
        assert!(LEIPZIG.starts_with('{'));
        let forecasts = parse(LEIPZIG).unwrap();
        assert_eq!(forecasts.len(), 1);
        let forecast = &forecasts[0];
        assert_eq!(forecast.timezone, "Europe/Berlin");
        assert_eq!(forecast.utc_offset_seconds, 3600);
        assert!((forecast.elevation - 111.0).abs() < 1e-9);
        assert_eq!(forecast.fetched_at, fetched_at());
        assert_twelve_full_days(forecast);
    }

    #[test]
    fn the_current_block_has_the_gusts_the_clouds_and_the_freezing_level() {
        let forecast = &parse(LEIPZIG).unwrap()[0];
        let current = &forecast.current;
        assert_eq!(current.time.to_string(), "2026-11-19T22:45:00");
        assert_eq!(current.temperature, Some(10.5));
        assert_eq!(current.felt_temperature, Some(7.1));
        assert_eq!(current.humidity, Some(73));
        assert_eq!(current.weather_code, Some(3));
        assert_eq!(current.is_day, Some(false));
        assert_eq!(current.wind_speed, Some(16.4));
        assert_eq!(current.wind_direction, Some(237));
        assert_eq!(current.wind_gusts, Some(39.6));
        assert_eq!(current.cloud_cover, Some(100));
        assert_eq!(current.snow_depth, Some(0.0));
        assert_eq!(current.freezing_level, Some(1600.0));
        assert_eq!(current.precipitation, Some(0.0));
    }

    /// The fixture with a `null` in each listed field of `current`.
    fn current_with_nulls(names: &[&str]) -> Current {
        let mut forecasts = changed(|value| {
            for name in names {
                value["current"][name] = Value::Null;
            }
        })
        .unwrap();
        assert_twelve_full_days(&forecasts[0]);
        forecasts.remove(0).current
    }

    #[test]
    fn a_null_in_current_takes_the_value_of_the_current_hour() {
        let current = current_with_nulls(&[
            "temperature_2m",
            "weather_code",
            "is_day",
            "wind_speed_10m",
            "wind_direction_10m",
            "wind_gusts_10m",
            "precipitation",
        ]);
        assert_eq!(current.temperature, Some(10.5));
        assert_eq!(current.weather_code, Some(61));
        assert_eq!(current.is_day, Some(false));
        assert_eq!(current.wind_speed, Some(14.2));
        assert_eq!(current.wind_direction, Some(234));
        assert_eq!(current.wind_gusts, Some(33.8));
        assert_eq!(current.precipitation, Some(0.1));
        assert_eq!(current.humidity, Some(73), "the other values stay");
    }

    #[test]
    fn a_null_without_an_hourly_column_is_no_value() {
        let current = current_with_nulls(&[
            "apparent_temperature",
            "relative_humidity_2m",
            "cloud_cover",
            "snow_depth",
            "freezing_level_height",
        ]);
        assert_eq!(current.felt_temperature, None);
        assert_eq!(current.humidity, None);
        assert_eq!(current.cloud_cover, None);
        assert_eq!(current.snow_depth, None);
        assert_eq!(current.freezing_level, None);
        assert_eq!(current.temperature, Some(10.5));
    }

    #[test]
    fn a_null_in_current_and_in_its_hour_is_no_value() {
        let current = {
            let mut forecasts = changed(|value| {
                value["current"]["wind_speed_10m"] = Value::Null;
                value["current"]["weather_code"] = Value::Null;
                value["hourly"]["wind_speed_10m"][22] = Value::Null;
                value["hourly"]["weather_code"][22] = Value::Null;
            })
            .unwrap();
            forecasts.remove(0).current
        };
        assert_eq!(current.wind_speed, None);
        assert_eq!(current.weather_code, None);
        assert_eq!(current.wind_direction, Some(237));
    }

    #[test]
    fn a_current_hour_outside_the_hourly_rows_gives_no_stand_in() {
        let forecasts = changed(|value| {
            value["current"]["time"] = json!("2027-01-01T00:15");
            value["current"]["temperature_2m"] = Value::Null;
        })
        .unwrap();
        assert_eq!(forecasts[0].current.temperature, None);
    }

    #[test]
    fn the_snow_depth_turns_from_metres_into_centimetres() {
        let forecasts = changed(|value| value["current"]["snow_depth"] = json!(0.12)).unwrap();
        let depth = forecasts[0].current.snow_depth.unwrap();
        assert!((depth - 12.0).abs() < 1e-9);
    }

    #[test]
    fn a_missing_or_null_new_current_value_is_no_value() {
        let forecasts = changed(|value| {
            value["hourly"]
                .as_object_mut()
                .unwrap()
                .remove("wind_gusts_10m");
            let current = value["current"].as_object_mut().unwrap();
            current.remove("wind_gusts_10m");
            current.remove("cloud_cover");
            current.insert("snow_depth".into(), Value::Null);
            current.insert("freezing_level_height".into(), Value::Null);
        })
        .unwrap();
        let current = &forecasts[0].current;
        assert_eq!(current.wind_gusts, None);
        assert_eq!(current.cloud_cover, None);
        assert_eq!(current.snow_depth, None);
        assert_eq!(current.freezing_level, None);
    }

    #[test]
    fn a_missing_or_null_new_column_is_no_value() {
        let forecasts = changed(|value| {
            let hourly = value["hourly"].as_object_mut().unwrap();
            hourly.remove("wind_gusts_10m");
            hourly["snowfall"][0] = Value::Null;
            let daily = value["daily"].as_object_mut().unwrap();
            daily.remove("uv_index_max");
            daily.remove("sunshine_duration");
            daily["wind_gusts_10m_max"][0] = Value::Null;
            daily["snowfall_sum"] = json!([]);
        })
        .unwrap();
        let day = &forecasts[0].days[0];
        assert_eq!(day.hours[0].wind_gusts, None);
        assert_eq!(day.hours[0].snowfall, None);
        assert_eq!(day.hours[1].snowfall, Some(0.0));
        assert_eq!(day.wind_gusts_max, None);
        assert_eq!(day.snowfall_sum, None);
        assert_eq!(day.uv_index_max, None);
        assert_eq!(day.sunshine_duration, None);
        assert_eq!(forecasts[0].days[1].wind_gusts_max, Some(41.0));
    }

    #[test]
    fn the_fixture_has_snow_in_the_hours_and_in_the_sum() {
        let forecast = &parse(LEIPZIG).unwrap()[0];
        let day = &forecast.days[7];
        assert_eq!(day.snowfall_sum, Some(2.63));
        assert_eq!(day.hours[20].snowfall, Some(0.63));
        assert_eq!(day.hours[0].snowfall, Some(0.0));
        assert_eq!(forecast.days[2].sunshine_duration, Some(26218.91));
        assert_eq!(forecast.days[2].uv_index_max, Some(1.4));
    }

    #[test]
    fn the_first_day_has_its_hours_and_its_daily_values() {
        let day = &parse(LEIPZIG).unwrap()[0].days[0];
        assert_eq!(day.date.to_string(), "2026-11-19");
        assert_eq!(day.weather_code, 80);
        assert!((day.temperature_max - 10.7).abs() < 1e-9);
        assert!((day.temperature_min - 8.4).abs() < 1e-9);
        assert!((day.precipitation_sum - 3.4).abs() < 1e-9);
        assert_eq!(day.precipitation_probability_max, Some(100));
        assert!((day.wind_speed_max - 16.8).abs() < 1e-9);
        assert_eq!(day.wind_direction_dominant, 219);
        assert_eq!(day.wind_gusts_max, Some(39.6));
        assert_eq!(day.snowfall_sum, Some(0.0));
        assert_eq!(day.uv_index_max, Some(0.6));
        assert_eq!(day.sunshine_duration, Some(0.0));
        assert_eq!(day.hours[0].wind_gusts, Some(34.9));
        assert_eq!(day.sunrise.unwrap().to_string(), "2026-11-19T07:34:00");
        assert_eq!(day.sunset.unwrap().to_string(), "2026-11-19T16:16:00");
        let night = &day.hours[0];
        assert_eq!(night.time.to_string(), "2026-11-19T00:00:00");
        assert!(!night.is_day);
        assert!(day.hours[12].is_day);
    }

    #[test]
    fn the_fixture_of_two_places_is_an_array_and_parses() {
        assert!(LEIPZIG_LISBOA.starts_with('['));
        let forecasts = parse(LEIPZIG_LISBOA).unwrap();
        assert_eq!(forecasts.len(), 2);
        assert_eq!(forecasts[0].timezone, "Europe/Berlin");
        assert_eq!(forecasts[1].timezone, "Europe/Lisbon");
        assert_eq!(forecasts[1].utc_offset_seconds, 0);
        for forecast in &forecasts {
            assert_twelve_full_days(forecast);
            assert!(forecast.current.wind_gusts.is_some());
            assert!(forecast.current.freezing_level.is_some());
        }
    }

    #[test]
    fn a_null_probability_is_no_value() {
        let forecasts = changed(|value| {
            value["hourly"]["precipitation_probability"][3] = Value::Null;
            value["daily"]["precipitation_probability_max"][0] = Value::Null;
            // The end of a long forecast: the last day has no probability at all.
            for hour in 264..288 {
                value["hourly"]["precipitation_probability"][hour] = Value::Null;
            }
            value["daily"]["precipitation_probability_max"][11] = Value::Null;
        })
        .unwrap();
        let last = &forecasts[0].days[11];
        assert_eq!(last.precipitation_probability_max, None);
        assert!(
            last.hours
                .iter()
                .all(|hour| hour.precipitation_probability.is_none())
        );
        assert_eq!(
            forecasts[0].days[0].hours[3].precipitation_probability,
            None
        );
        assert_eq!(forecasts[0].days[0].precipitation_probability_max, None);
    }

    #[test]
    fn a_missing_sun_time_is_no_value() {
        let forecasts = changed(|value| {
            value["daily"]["sunrise"][0] = json!("");
            value["daily"]["sunset"][0] = Value::Null;
        })
        .unwrap();
        assert_eq!(forecasts[0].days[0].sunrise, None);
        assert_eq!(forecasts[0].days[0].sunset, None);
        assert!(forecasts[0].days[1].sunrise.is_some());
    }

    #[test]
    fn a_bad_sun_time_is_an_error() {
        let error = changed(|value| value["daily"]["sunrise"][0] = json!("dawn")).unwrap_err();
        let text = format!("{error:#}");
        assert!(text.contains("daily sunrise in row 0"), "{text}");
    }

    #[test]
    fn a_null_in_an_hourly_column_drops_only_that_hour() {
        let forecasts = changed(|value| {
            value["hourly"]["temperature_2m"][5] = Value::Null;
            value["hourly"]["is_day"][30] = Value::Null;
        })
        .unwrap();
        let days = &forecasts[0].days;
        assert_eq!(days.len(), 12);
        assert_eq!(days[0].hours.len(), 23);
        assert!(days[0].hours.iter().all(|hour| hour.time.hour() != 5));
        assert_eq!(days[1].hours.len(), 23);
        assert!(days[2..].iter().all(|day| day.hours.len() == 24));
    }

    #[test]
    fn a_null_in_a_daily_column_drops_only_that_day() {
        let forecasts =
            changed(|value| value["daily"]["precipitation_sum"][11] = Value::Null).unwrap();
        let days = &forecasts[0].days;
        assert_eq!(days.len(), 11);
        assert!(days.iter().all(|day| day.hours.len() == 24));
    }

    #[test]
    fn a_day_with_only_null_hours_drops_out() {
        let forecasts = changed(|value| {
            for row in 0..24 {
                value["hourly"]["weather_code"][row] = Value::Null;
            }
        })
        .unwrap();
        assert_eq!(forecasts[0].days.len(), 11);
    }

    #[test]
    fn a_place_without_a_usable_hour_is_an_error() {
        let error = changed(|value| {
            let rows = value["hourly"]["time"].as_array().map_or(0, Vec::len);
            for row in 0..rows {
                value["hourly"]["wind_speed_10m"][row] = Value::Null;
            }
        })
        .unwrap_err();
        let text = format!("{error:#}");
        assert!(text.contains("no day with a usable hour"), "{text}");
        assert!(
            text.contains("first drop: hourly wind_speed_10m has no value in row 0"),
            "{text}"
        );
        assert!(text.contains("forecast 1"), "{text}");
    }

    #[test]
    fn an_answer_without_nulls_keeps_all_hours() {
        let forecasts = parse(LEIPZIG).unwrap();
        assert_twelve_full_days(&forecasts[0]);
    }

    #[test]
    fn a_short_column_drops_the_rows_without_a_value() {
        let error = changed(|value| {
            value["daily"]["wind_speed_10m_max"] = json!([]);
        })
        .unwrap_err();
        let text = format!("{error:#}");
        assert!(
            text.contains("first drop: daily wind_speed_10m_max has no value in row 0"),
            "{text}"
        );
    }

    #[test]
    fn a_day_without_hours_is_an_error() {
        let error = changed(|value| {
            value["daily"]["time"][11] = json!("2026-12-24");
        })
        .unwrap_err();
        let text = format!("{error:#}");
        assert!(text.contains("2026-12-24 has no hours"), "{text}");
    }

    #[test]
    fn is_day_one_is_the_day() {
        let forecasts = changed(|value| value["current"]["is_day"] = json!(1)).unwrap();
        assert_eq!(forecasts[0].current.is_day, Some(true));
    }

    #[test]
    fn an_answer_without_a_forecast_is_an_error() {
        let error = parse(r#"{"error":true,"reason":"Latitude must be in range of -90 to 90."}"#)
            .unwrap_err();
        assert!(format!("{error:#}").contains("missing field"), "{error:#}");
        assert!(parse("[]").unwrap().is_empty());
    }

    #[tokio::test]
    async fn fetch_asks_once_for_all_places_and_names_the_ids() {
        let server = Server::start(vec![("/v1/forecast", Reply::ok(LEIPZIG_LISBOA))]).await;
        let client = http::http_client(std::time::Duration::from_secs(5)).unwrap();
        let places = leipzig_and_lisboa();
        let fetched = fetch(&client, server.base(), &places, 12).await.unwrap();
        let forecasts = &fetched.forecasts;
        assert!(fetched.dropped.is_empty());
        let ids: Vec<_> = forecasts.iter().map(|(id, _)| id.to_string()).collect();
        assert_eq!(ids, ["51.3400_12.3700", "38.7200_-9.1400"]);
        assert_eq!(forecasts[1].1.timezone, "Europe/Lisbon");
        let requests = server.requests();
        assert_eq!(requests.len(), 1);
        for part in [
            "latitude=51.34%2C38.72",
            "longitude=12.37%2C-9.14",
            "timezone=auto",
            "forecast_days=12",
            "precipitation_probability",
            "wind_gusts_10m%2Ccloud_cover%2Csnow_depth%2Cfreezing_level_height",
            "wind_gusts_10m%2Csnowfall",
            "wind_gusts_10m_max%2Csnowfall_sum%2Cuv_index_max%2Csunshine_duration",
            "sunrise",
        ] {
            assert!(requests[0].contains(part), "{part} in {}", requests[0]);
        }
        assert!(!requests[0].contains("pressure"));
    }

    #[tokio::test]
    async fn fetch_of_one_place_parses_the_object() {
        let server = Server::start(vec![("/v1/forecast", Reply::ok(LEIPZIG))]).await;
        let client = http::http_client(std::time::Duration::from_secs(5)).unwrap();
        let fetched = fetch(&client, server.base(), &[place(51.34, 12.37)], 12)
            .await
            .unwrap();
        assert_eq!(fetched.forecasts.len(), 1);
        assert_twelve_full_days(&fetched.forecasts[0].1);
    }

    #[tokio::test]
    async fn fetch_without_places_sends_no_request() {
        let server = Server::start(vec![]).await;
        let client = http::http_client(std::time::Duration::from_secs(5)).unwrap();
        assert!(
            fetch(&client, server.base(), &[], 12)
                .await
                .unwrap()
                .forecasts
                .is_empty()
        );
        assert!(server.requests().is_empty());
    }

    #[tokio::test]
    async fn fetch_with_a_wrong_number_of_forecasts_is_an_error() {
        let server = Server::start(vec![("/v1/forecast", Reply::ok(LEIPZIG))]).await;
        let client = http::http_client(std::time::Duration::from_secs(5)).unwrap();
        let error = fetch(&client, server.base(), &leipzig_and_lisboa(), 12)
            .await
            .unwrap_err();
        assert!(format!("{error:#}").contains("1 forecasts for 2 places"));
    }

    #[tokio::test]
    async fn fetch_reports_the_status_of_the_server() {
        let server = Server::start(vec![("/v1/forecast", Reply::status(429))]).await;
        let client = http::http_client(std::time::Duration::from_secs(5)).unwrap();
        let error = fetch(&client, server.base(), &[place(51.34, 12.37)], 12)
            .await
            .unwrap_err();
        assert!(format!("{error:#}").contains("429"));
    }

    #[tokio::test]
    async fn fetch_keeps_the_other_places_when_one_has_no_usable_hour() {
        let mut value: Value = serde_json::from_str(LEIPZIG_LISBOA).unwrap();
        let rows = value[1]["hourly"]["time"].as_array().map_or(0, Vec::len);
        for row in 0..rows {
            value[1]["hourly"]["temperature_2m"][row] = Value::Null;
        }
        let server = Server::start(vec![("/v1/forecast", Reply::ok(value.to_string()))]).await;
        let client = http::http_client(std::time::Duration::from_secs(5)).unwrap();
        let fetched = fetch(&client, server.base(), &leipzig_and_lisboa(), 12)
            .await
            .unwrap();
        let ids: Vec<_> = fetched
            .forecasts
            .iter()
            .map(|(id, _)| id.to_string())
            .collect();
        assert_eq!(ids, ["51.3400_12.3700"]);
        assert_twelve_full_days(&fetched.forecasts[0].1);
        assert_eq!(fetched.dropped.len(), 1);
        assert_eq!(fetched.dropped[0].place, "38.7200, -9.1400");
        assert!(
            fetched.dropped[0]
                .reason
                .starts_with("no day with a usable hour is left"),
            "{}",
            fetched.dropped[0].reason
        );
    }

    #[tokio::test]
    async fn fetch_of_a_single_place_without_a_usable_hour_drops_it() {
        let mut value: Value = serde_json::from_str(LEIPZIG).unwrap();
        let rows = value["hourly"]["time"].as_array().map_or(0, Vec::len);
        for row in 0..rows {
            value["hourly"]["temperature_2m"][row] = Value::Null;
        }
        let server = Server::start(vec![("/v1/forecast", Reply::ok(value.to_string()))]).await;
        let client = http::http_client(std::time::Duration::from_secs(5)).unwrap();
        let fetched = fetch(&client, server.base(), &[place(51.34, 12.37)], 12)
            .await
            .unwrap();
        assert!(fetched.forecasts.is_empty());
        assert_eq!(fetched.dropped.len(), 1);
        assert!(
            fetched.dropped[0]
                .reason
                .contains("no day with a usable hour")
        );
    }
}
