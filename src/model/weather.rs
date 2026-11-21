//! The weather types: `PlaceId`, `Place`, `Forecast`, `Current`, `Hour` and `Day`.
//! Units are metric: °C, mm, cm, m, km/h and %. Every time is the local time of the place.

use anyhow::bail;
use jiff::{
    Timestamp,
    civil::{Date, DateTime},
};
use serde::{Deserialize, Serialize};

/// The file-safe id of a place. It comes from the coordinates, so a rename keeps the cache.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct PlaceId(String);

impl PlaceId {
    /// The id as text. It is the name of the cache file without its extension.
    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for PlaceId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// One entry of the list. Its coordinates identify it, so a rename keeps the cache.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(from = "StoredPlace")]
pub(crate) struct Place {
    pub(crate) latitude: f64,
    pub(crate) longitude: f64,
    /// The name with its region, for example `Leipzig, Saxony`, so `R` edits both.
    pub(crate) name: Option<String>,
    pub(crate) country: Option<String>,
    pub(crate) starred: bool,
}

/// A place as `places.toml` of wettr holds it. An older file has a `region` key, which joins the
/// name. The key `favorite` is the star.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StoredPlace {
    latitude: f64,
    longitude: f64,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    region: Option<String>,
    #[serde(default)]
    country: Option<String>,
    #[serde(default, rename = "favorite")]
    starred: bool,
}

impl From<StoredPlace> for Place {
    fn from(stored: StoredPlace) -> Self {
        let name = match stored.name {
            Some(name) if !name.is_empty() => Some(with_region(name, stored.region.as_deref())),
            other => other,
        };
        Self {
            latitude: stored.latitude,
            longitude: stored.longitude,
            name,
            country: stored.country,
            starred: stored.starred,
        }
    }
}

/// `name, region` as the search and Nominatim give them, or the name alone without a region.
pub(crate) fn with_region(name: String, region: Option<&str>) -> String {
    match region.filter(|region| !region.is_empty()) {
        Some(region) => format!("{name}, {region}"),
        None => name,
    }
}

/// The coordinates rounded to 4 decimals. Adding 0.0 turns a negative zero into zero.
fn rounded(degrees: f64) -> f64 {
    (degrees * 1e4).round() / 1e4 + 0.0
}

fn non_empty(value: Option<&String>) -> Option<&str> {
    value.map(String::as_str).filter(|text| !text.is_empty())
}

impl Place {
    /// A place without a name, for coordinates that the user typed. It is not starred.
    pub(crate) const fn at(latitude: f64, longitude: f64) -> Self {
        Self {
            latitude,
            longitude,
            name: None,
            country: None,
            starred: false,
        }
    }

    /// The coordinates rounded to the 4 decimals of the id, as the store keeps them.
    pub(crate) fn rounded(&self) -> (f64, f64) {
        (rounded(self.latitude), rounded(self.longitude))
    }

    /// The file-safe id from the coordinates, for example `51.3396_12.3713`. It names the
    /// cache file.
    pub(crate) fn id(&self) -> PlaceId {
        PlaceId(format!(
            "{:.4}_{:.4}",
            rounded(self.latitude),
            rounded(self.longitude)
        ))
    }

    /// The name, or the coordinates without a name.
    pub(crate) fn title(&self) -> String {
        non_empty(self.name.as_ref()).map_or_else(|| self.coordinates(), str::to_owned)
    }

    /// The name up to its first comma, for the narrow status bar: `Leipzig` of `Leipzig, Saxony`.
    pub(crate) fn short_name(&self) -> String {
        let title = self.title();
        match self.name.as_deref().and_then(|name| name.split_once(',')) {
            Some((short, _)) if !short.trim().is_empty() => short.trim().to_owned(),
            _ => title,
        }
    }

    /// The coordinates with 4 decimals.
    pub(crate) fn coordinates(&self) -> String {
        format!(
            "{:.4}, {:.4}",
            rounded(self.latitude),
            rounded(self.longitude)
        )
    }

    pub(crate) fn validate(&self) -> anyhow::Result<()> {
        if !(-90.0..=90.0).contains(&self.latitude) {
            bail!(
                "latitude must be from -90 to 90, but it is {}",
                self.latitude
            );
        }
        if !(-180.0..=180.0).contains(&self.longitude) {
            bail!(
                "longitude must be from -180 to 180, but it is {}",
                self.longitude
            );
        }
        Ok(())
    }
}

/// The forecast of one place, as Open-Meteo sends it, plus the time of the fetch.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct Forecast {
    /// The IANA name of the time zone of the place, for example `Europe/Berlin`.
    pub(crate) timezone: String,
    /// The offset of the zone to UTC at the time of the fetch.
    pub(crate) utc_offset_seconds: i32,
    /// The height of the place in metres.
    pub(crate) elevation: f64,
    /// The cache shows this time, and the list entry turns faint when it is old.
    pub(crate) fetched_at: Timestamp,
    pub(crate) current: Current,
    pub(crate) days: Vec<Day>,
}

/// The weather now. Open-Meteo updates it every 15 minutes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct Current {
    pub(crate) time: DateTime,
    pub(crate) temperature: f64,
    pub(crate) felt_temperature: f64,
    /// In percent.
    pub(crate) humidity: u8,
    /// The WMO weather code.
    pub(crate) weather_code: u8,
    pub(crate) is_day: bool,
    /// In km/h.
    pub(crate) wind_speed: f64,
    /// The direction that the wind comes from, in degrees.
    pub(crate) wind_direction: u16,
    /// In km/h.
    pub(crate) wind_gusts: Option<f64>,
    /// In percent.
    pub(crate) cloud_cover: Option<u8>,
    /// In cm. Open-Meteo sends metres.
    pub(crate) snow_depth: Option<f64>,
    /// The height of the 0 °C line, in metres above sea level.
    pub(crate) freezing_level: Option<f64>,
    /// In mm.
    pub(crate) precipitation: f64,
}

/// One hour of the forecast.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct Hour {
    pub(crate) time: DateTime,
    pub(crate) temperature: f64,
    /// In mm.
    pub(crate) precipitation: f64,
    /// In percent. Open-Meteo has no value for some hours.
    pub(crate) precipitation_probability: Option<u8>,
    pub(crate) weather_code: u8,
    pub(crate) is_day: bool,
    /// In km/h.
    pub(crate) wind_speed: f64,
    pub(crate) wind_direction: u16,
    /// In km/h.
    pub(crate) wind_gusts: Option<f64>,
    /// In cm.
    pub(crate) snowfall: Option<f64>,
}

/// One day of the forecast: its hours and its daily values.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct Day {
    pub(crate) date: Date,
    /// The 24 hours of the day in order.
    pub(crate) hours: Vec<Hour>,
    pub(crate) weather_code: u8,
    pub(crate) temperature_max: f64,
    pub(crate) temperature_min: f64,
    /// In mm.
    pub(crate) precipitation_sum: f64,
    pub(crate) precipitation_probability_max: Option<u8>,
    /// The strongest wind of the day, in km/h.
    pub(crate) wind_speed_max: f64,
    pub(crate) wind_direction_dominant: u16,
    /// The strongest gust of the day, in km/h.
    pub(crate) wind_gusts_max: Option<f64>,
    /// In cm.
    pub(crate) snowfall_sum: Option<f64>,
    pub(crate) uv_index_max: Option<f64>,
    /// In seconds.
    pub(crate) sunshine_duration: Option<f64>,
    /// Open-Meteo has no sunrise and sunset in the polar night and in the midnight sun.
    pub(crate) sunrise: Option<DateTime>,
    pub(crate) sunset: Option<DateTime>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> anyhow::Result<Place> {
        let place: Place = toml::from_str(text)?;
        place.validate()?;
        Ok(place)
    }

    fn place(latitude: f64, longitude: f64) -> Place {
        parse(&format!(
            "latitude = {latitude:?}\nlongitude = {longitude:?}"
        ))
        .unwrap()
    }

    #[test]
    fn only_the_coordinates_are_required() {
        let only = parse("latitude = 1.5\nlongitude = -2.5").unwrap();
        assert_eq!(only.name, None);
        assert_eq!(only.country, None);
        assert!(!only.starred);
    }

    #[test]
    fn a_place_reads_all_keys() {
        let leipzig = parse(
            "latitude = 51.33962\nlongitude = 12.37129\nname = \"Leipzig, Saxony\"\n\
             country = \"Germany\"\nfavorite = true",
        )
        .unwrap();
        assert!((leipzig.latitude - 51.33962).abs() < 1e-9);
        assert_eq!(leipzig.name.as_deref(), Some("Leipzig, Saxony"));
        assert_eq!(leipzig.country.as_deref(), Some("Germany"));
        assert!(leipzig.starred);
    }

    #[test]
    fn an_old_region_key_joins_the_name() {
        let read = |keys: &str| parse(&format!("latitude = 1.0\nlongitude = 1.0\n{keys}")).unwrap();
        let joined = read("name = \"Leipzig\"\nregion = \"Saxony\"");
        assert_eq!(joined.name.as_deref(), Some("Leipzig, Saxony"));
        let empty = read("name = \"Leipzig\"\nregion = \"\"");
        assert_eq!(empty.name.as_deref(), Some("Leipzig"));
        assert_eq!(read("region = \"Saxony\"").name, None);
        assert_eq!(
            read("name = \"\"\nregion = \"Saxony\"").name.as_deref(),
            Some("")
        );
    }

    #[test]
    fn a_place_without_a_coordinate_is_an_error() {
        parse("latitude = 1.5").unwrap_err();
        parse("longitude = 1.5").unwrap_err();
        parse("name = \"A\"").unwrap_err();
    }

    #[test]
    fn an_id_key_is_an_error() {
        parse("id = \"a\"\nlatitude = 1.0\nlongitude = 1.0").unwrap_err();
    }

    #[test]
    fn the_id_is_the_rounded_coordinates() {
        assert_eq!(place(51.33962, 12.37129).id().as_str(), "51.3396_12.3713");
        assert_eq!(place(69.6496, 18.95508).id().as_str(), "69.6496_18.9551");
        assert_eq!(
            place(-33.8488, 151.1955).id().to_string(),
            "-33.8488_151.1955"
        );
    }

    #[test]
    fn the_id_has_no_negative_zero() {
        assert_eq!(place(-0.00001, -0.00002).id().as_str(), "0.0000_0.0000");
    }

    #[test]
    fn the_title_follows_the_rules() {
        let mut leipzig = place(51.33962, 12.37129);
        assert_eq!(leipzig.title(), "51.3396, 12.3713");
        leipzig.name = Some(String::new());
        assert_eq!(leipzig.title(), "51.3396, 12.3713");
        leipzig.name = Some("Leipzig, Saxony".to_owned());
        assert_eq!(leipzig.title(), "Leipzig, Saxony");
        assert_eq!(place(-33.8488, 151.1955).title(), "-33.8488, 151.1955");
    }

    #[test]
    fn the_short_name_ends_at_the_first_comma() {
        let mut talheim = place(48.771, 9.882);
        assert_eq!(talheim.short_name(), "48.7710, 9.8820");
        talheim.name = Some("Talheim".to_owned());
        assert_eq!(talheim.short_name(), "Talheim");
        talheim.name = Some("Talheim, Example Region, Germany".to_owned());
        assert_eq!(talheim.short_name(), "Talheim");
        talheim.name = Some(", Example Region".to_owned());
        assert_eq!(talheim.short_name(), ", Example Region");
    }

    #[test]
    fn a_latitude_out_of_range_names_the_key_and_the_range() {
        for value in ["91.0", "-90.5"] {
            let error = parse(&format!("latitude = {value}\nlongitude = 0.0")).unwrap_err();
            let text = format!("{error:#}");
            assert!(text.contains("latitude must be from -90 to 90"), "{text}");
        }
    }

    #[test]
    fn a_longitude_out_of_range_names_the_key_and_the_range() {
        for value in ["180.5", "-181.0"] {
            let error = parse(&format!("latitude = 0.0\nlongitude = {value}")).unwrap_err();
            let text = format!("{error:#}");
            assert!(
                text.contains("longitude must be from -180 to 180"),
                "{text}"
            );
        }
    }

    #[test]
    fn the_limits_are_valid() {
        parse("latitude = 90.0\nlongitude = -180.0").unwrap();
        parse("latitude = -90\nlongitude = 180").unwrap();
    }
}
