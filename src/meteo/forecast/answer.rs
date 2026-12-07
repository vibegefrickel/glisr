//! The parse of the answer of Open-Meteo: the raw columns and their turn into one forecast for
//! each place.

use anyhow::{Context, bail};
use jiff::{
    Timestamp,
    civil::{Date, DateTime},
    tz::{Offset, TimeZone},
};
use serde::Deserialize;
use serde_json::Value;

use crate::model::{Current, Day, Forecast, Hour};

/// The answer for one place is an object, and for several places an array of objects.
#[derive(Debug)]
pub(super) enum Answer {
    Many(Vec<RawForecast>),
    One(Box<RawForecast>),
}

impl Answer {
    /// Reads from a `Value`, not through an untagged enum, so that the error names the field
    /// that is missing or wrong.
    pub(super) fn from_value(value: Value) -> anyhow::Result<Self> {
        if value.is_array() {
            Ok(Self::Many(Vec::<RawForecast>::deserialize(value)?))
        } else {
            Ok(Self::One(Box::new(RawForecast::deserialize(value)?)))
        }
    }

    /// One result for each place of the answer, so that one bad place does not fail the others.
    /// `labels` name the places in the log.
    pub(super) fn into_forecasts(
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
pub(super) struct RawForecast {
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
    fn into_forecast(mut self, fetched_at: Timestamp, place: &str) -> anyhow::Result<Forecast> {
        wall_clock(
            &mut self.hourly.time,
            self.utc_offset_seconds,
            &self.timezone,
        );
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

/// Open-Meteo labels the whole series with the offset of today, so each hour on the other side
/// of a change of the summer time is one hour off. Gives each label the wall-clock time of
/// `timezone`. A zone that jiff does not know keeps the labels.
fn wall_clock(labels: &mut [DateTime], offset_seconds: i32, timezone: &str) {
    let (Ok(offset), Ok(zone)) = (
        Offset::from_seconds(offset_seconds),
        TimeZone::get(timezone),
    ) else {
        return;
    };
    for label in labels {
        if let Ok(moment) = offset.to_timestamp(*label) {
            *label = zone.to_datetime(moment);
        }
    }
}

/// Each day takes the hours with its date. The hours come in order, so one pass is enough. An
/// hour before the first day, after a change of the summer time, drops out. An hour or a day
/// with a `null` in a required column drops out. A place with no day left is an error that names
/// the first drop.
fn days(hourly: &RawHourly, daily: &RawDaily, place: &str) -> anyhow::Result<Vec<Day>> {
    let mut rows = (0..hourly.time.len()).peekable();
    let mut days = Vec::with_capacity(daily.time.len());
    let mut first_drop: Option<String> = None;
    for (row, &date) in daily.time.iter().enumerate() {
        while rows
            .next_if(|&hour_row| hourly.time[hour_row].date() < date)
            .is_some()
        {}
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
            Ok(day) => days.push(with_optional_columns(day, daily, row)),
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

/// The optional columns of a day. A missing value loses only its field.
fn with_optional_columns(day: Day, daily: &RawDaily, row: usize) -> Day {
    Day {
        precipitation_probability_max: optional(&daily.precipitation_probability_max, row),
        wind_gusts_max: optional(&daily.wind_gusts_10m_max, row),
        snowfall_sum: optional(&daily.snowfall_sum, row),
        uv_index_max: optional(&daily.uv_index_max, row),
        sunshine_duration: optional(&daily.sunshine_duration, row),
        ..day
    }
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
    })
}
