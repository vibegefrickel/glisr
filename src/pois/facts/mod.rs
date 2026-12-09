//! The facts of a POI for its popup on the map: the OSM tags that the fetch keeps, in words, the
//! opening hours one rule per line, the elevation of the track at the POI and the way to the next
//! water. Pure.

use std::collections::{BTreeMap, HashMap};

use crate::{
    chart::profile,
    model::{Poi, PoiCategory, PoiGroup, host},
};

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

/// The website of a POI for `ow`: `website`, else `contact:website`. OSM often has a value
/// without a scheme, such as `www.example.org`, and it gets `https://`.
pub(crate) fn website(poi: &Poi) -> Option<String> {
    let url = poi
        .tags
        .get("website")
        .or_else(|| poi.tags.get("contact:website"))?;
    Some(if url.contains("://") {
        url.clone()
    } else {
        format!("https://{url}")
    })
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

/// The elevation of the track at `at_m`, linear between the points of `series`, as the marker
/// of the profile reads it. A POI past the last point takes the last elevation.
fn elevation_at(series: &[(f64, f64)], at_m: u32) -> Option<f64> {
    let last = series.last()?.0;
    profile::at(series, f64::from(at_m).min(last))
}

/// The distance along the track within which the POIs of one category share a row of a box,
/// so the restaurants of a town take one row.
pub(crate) const ROW_M: u32 = 300;

/// The rows of a box of POIs: each POI of `pois` joins the row of its category whose last POI
/// lies at most `ROW_M` before it along the track, else it starts a row. The rows keep the order
/// of their first POI. `pois` come in the order of the track, so the newest row of a category is
/// its only candidate, and one pass does it.
pub(crate) fn rows<'a>(pois: &[&'a Poi]) -> Vec<Vec<&'a Poi>> {
    let mut rows: Vec<Vec<&'a Poi>> = Vec::new();
    let mut newest: HashMap<PoiCategory, usize> = HashMap::new();
    for &poi in pois {
        let near = newest
            .get(&poi.category)
            .and_then(|&index| rows.get_mut(index))
            .filter(|row| {
                row.last()
                    .is_some_and(|last| poi.at_m.saturating_sub(last.at_m) <= ROW_M)
            });
        if let Some(row) = near {
            row.push(poi);
        } else {
            newest.insert(poi.category, rows.len());
            rows.push(vec![poi]);
        }
    }
    rows
}

/// The number of the row of each POI of `pois`, by its OSM id: the rows of every group in the
/// order of the track, from 1. The sheet, the boxes and the maps show the same number.
pub(crate) fn numbers<'a>(pois: &[&'a Poi]) -> HashMap<&'a str, usize> {
    rows(pois)
        .iter()
        .enumerate()
        .flat_map(|(index, row)| row.iter().map(move |poi| (poi.osm_id.as_str(), index + 1)))
        .collect()
}

/// The shortest stretch without water that the box `Water gaps` lists, in metres.
pub(crate) const GAP_MIN_M: u32 = 5000;

/// The stretches without a water point along a track of `length_m`, in the order of the track:
/// from the start, from each POI of the group Water and to the end. The first stretch always
/// stays, because it gives the water to carry from the start. The others need `GAP_MIN_M`.
pub(crate) fn water_gaps(pois: &[&Poi], length_m: u32) -> Vec<(u32, u32)> {
    let mut stops: Vec<u32> = pois
        .iter()
        .filter(|poi| poi.category.group() == PoiGroup::Water)
        .map(|poi| poi.at_m.min(length_m))
        .collect();
    stops.extend([0, length_m]);
    stops.sort_unstable();
    stops
        .windows(2)
        .filter_map(|pair| Some((*pair.first()?, *pair.last()?)))
        .enumerate()
        .filter(|&(index, (from, to))| index == 0 || to - from >= GAP_MIN_M)
        .map(|(_, gap)| gap)
        .collect()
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
