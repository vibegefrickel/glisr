//! The facts of a POI for its popup on the map: the OSM tags that the fetch keeps, in words, the
//! opening hours one rule per line, the elevation of the track at the POI and the way to the next
//! water. Pure.

use std::collections::{BTreeMap, HashMap};

use crate::model::{Poi, PoiGroup, host};

/// The OSM tags that the fetch keeps, with the label of each in the popup, in the order of the
/// popup. `name` and `opening_hours` have fields of their own.
const KEPT: [(&str, &str); 24] = [
    ("drinking_water", "drinkable"),
    ("seasonal", "seasonal"),
    ("intermittent", "intermittent"),
    ("bottle", "bottle refill"),
    ("access", "access"),
    ("fee", "fee"),
    ("shelter_type", "shelter"),
    ("fireplace", "fireplace"),
    ("bench", "bench"),
    ("capacity", "capacity"),
    ("reservation", "reservation"),
    ("shop", "shop"),
    ("cuisine", "cuisine"),
    ("outdoor_seating", "seats outside"),
    ("railway", "railway"),
    ("operator", "operator"),
    ("ele", "elevation"),
    ("direction", "view to"),
    ("species", "species"),
    ("height", "height"),
    ("description", "about"),
    ("wikipedia", "wikipedia"),
    ("website", "website"),
    ("contact:website", "website"),
];

/// The tags with a value in metres, which get the unit when the value is a number.
const METRES: [&str; 2] = ["ele", "height"];

/// One line of the popup: a label and its value. A label is empty on the second and the later
/// rules of the opening hours.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Fact {
    pub(crate) label: &'static str,
    pub(crate) value: String,
}

/// The tags of an OSM element that the popup shows, so the store keeps no tag without a use.
pub(crate) fn kept(tags: &HashMap<String, String>) -> BTreeMap<String, String> {
    KEPT.iter()
        .filter_map(|(key, _)| Some(((*key).to_owned(), tags.get(*key)?.clone())))
        .collect()
}

/// The website of a POI for `ow`: `website`, else `contact:website`.
pub(crate) fn website(poi: &Poi) -> Option<&str> {
    poi.tags
        .get("website")
        .or_else(|| poi.tags.get("contact:website"))
        .map(String::as_str)
}

/// The page of the OSM element of a POI for `oo`: `node/123` gives its page on openstreetmap.org.
pub(crate) fn osm_url(poi: &Poi) -> String {
    format!("https://www.openstreetmap.org/{}", poi.osm_id)
}

/// The facts of `poi` in the order of the popup: the opening hours, the kept tags, the elevation
/// of the track at the POI from `series`, and the way to the next water point of `pois`.
pub(crate) fn facts(poi: &Poi, pois: &[&Poi], series: &[(f64, f64)]) -> Vec<Fact> {
    let mut facts: Vec<Fact> = poi
        .opening_hours
        .iter()
        .flat_map(|hours| hours.split(';'))
        .map(str::trim)
        .filter(|rule| !rule.is_empty())
        .enumerate()
        .map(|(index, rule)| Fact {
            label: if index == 0 { "open" } else { "" },
            value: rule.to_owned(),
        })
        .collect();
    let shown = |key: &str| key != "contact:website" || !poi.tags.contains_key("website");
    facts.extend(
        KEPT.iter()
            .filter(|(key, _)| shown(key))
            .filter_map(|(key, label)| {
                let value = poi.tags.get(*key)?;
                Some(Fact {
                    label,
                    value: words(key, value),
                })
            }),
    );
    if let Some(elevation) = elevation_at(series, poi.at_m) {
        facts.push(Fact {
            label: "track at",
            value: format!("{elevation:.0} m"),
        });
    }
    if let Some(metres) = next_water(pois, poi) {
        facts.push(Fact {
            label: "next water",
            value: format!("+{:.1} km", f64::from(metres) / 1000.0),
        });
    }
    facts
}

/// The value of the tag `key` in words: a website shows its host, a list its items with commas,
/// a key word its words, a height its unit.
fn words(key: &str, value: &str) -> String {
    if key.ends_with("website") {
        return host(value).to_owned();
    }
    if METRES.contains(&key) && value.trim().parse::<f64>().is_ok() {
        return format!("{} m", value.trim());
    }
    if key == "description" || key == "wikipedia" || key == "operator" {
        return value.to_owned();
    }
    value.replace('_', " ").replace(';', ", ")
}

/// The elevation of the track at `at_m`: the point of `series` nearest to that metre.
fn elevation_at(series: &[(f64, f64)], at_m: u32) -> Option<f64> {
    let at = f64::from(at_m);
    let after = series.partition_point(|&(distance, _)| distance < at);
    [after.checked_sub(1), Some(after)]
        .into_iter()
        .flatten()
        .filter_map(|index| series.get(index))
        .min_by(|left, right| (left.0 - at).abs().total_cmp(&(right.0 - at).abs()))
        .map(|&(_, elevation)| elevation)
}

/// The metres from `poi` to the next POI of the group Water further along the track.
fn next_water(pois: &[&Poi], poi: &Poi) -> Option<u32> {
    pois.iter()
        .filter(|other| other.category.group() == PoiGroup::Water)
        .filter(|other| other.at_m > poi.at_m)
        .map(|other| other.at_m - poi.at_m)
        .min()
}

#[cfg(test)]
mod tests;
