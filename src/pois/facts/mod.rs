//! The facts of a POI for its popup on the map: the OSM tags that the fetch keeps, in words, the
//! opening hours one rule per line, the elevation of the track at the POI and the way to the next
//! water. Pure.

use std::collections::{BTreeMap, HashMap};

use crate::{
    chart::profile,
    model::{Activity, Poi, PoiCategory, PoiGroup, host},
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
/// without a scheme, such as `www.example.org`, and it gets `https://`. A value with several
/// sites, such as `a.de;b.de`, gives the first.
pub(crate) fn website(poi: &Poi) -> Option<String> {
    let value = poi
        .tags
        .get("website")
        .or_else(|| poi.tags.get("contact:website"))?;
    let url = first_site(value)?;
    Some(if url.contains("://") {
        url.to_owned()
    } else {
        format!("https://{url}")
    })
}

/// The first site that is not empty of a tag value: OSM separates several values with `;`. The
/// popup and `ow` share it, so both show the same site.
fn first_site(value: &str) -> Option<&str> {
    value.split(';').map(str::trim).find(|url| !url.is_empty())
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
        return host(first_site(value).unwrap_or(value)).to_owned();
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
/// so the restaurants of a town take one row. A bike covers three to five times the distance of
/// a hike in a day, so its rows reach further.
pub(crate) const fn row_m(activity: Activity) -> u32 {
    match activity {
        Activity::Bike => 1000,
        Activity::Hike | Activity::Fastpack => 300,
    }
}

/// `true` when `poi` shows on a trip of `activity`, a group trip when `group` (the maintainer,
/// 2026-12-09). Every water source shows. A shop, a bakery, a café and a train station show
/// with a name, a restaurant with a name on a group trip only. A sight needs a name, and on a
/// bike trip a Wikipedia article too. A shelter and a trekking site show on foot only. The store
/// keeps every POI, so another activity shows them again.
pub(crate) fn shows(activity: Activity, group: bool, poi: &Poi) -> bool {
    let bike = activity == Activity::Bike;
    let named = poi
        .name
        .as_deref()
        .is_some_and(|name| !name.trim().is_empty());
    match poi.category {
        PoiCategory::DrinkingWater
        | PoiCategory::WaterTap
        | PoiCategory::Spring
        | PoiCategory::Cemetery
        | PoiCategory::Fuel => true,
        PoiCategory::Supermarket
        | PoiCategory::Bakery
        | PoiCategory::LateShop
        | PoiCategory::Cafe
        | PoiCategory::TrainStation => named,
        PoiCategory::Restaurant => named && group,
        PoiCategory::Viewpoint
        | PoiCategory::Castle
        | PoiCategory::Ruins
        | PoiCategory::Monument
        | PoiCategory::OldTree
        | PoiCategory::Peak
        | PoiCategory::Attraction => named && (!bike || poi.tags.contains_key("wikipedia")),
        PoiCategory::Shelter | PoiCategory::TrekkingSite => !bike,
    }
}

/// The rows of a box of POIs: each POI of `pois` joins the row of its category whose last POI
/// lies at most `row_m` before it along the track, else it starts a row. A row is a chain, so it
/// can cover more than `row_m`. The rows keep the order
/// of their first POI. `pois` come in the order of the track, so the newest row of a category is
/// its only candidate, and one pass does it.
pub(crate) fn rows<'a>(pois: &[&'a Poi], row_m: u32) -> Vec<Vec<&'a Poi>> {
    let mut rows: Vec<Vec<&'a Poi>> = Vec::new();
    let mut newest: HashMap<PoiCategory, usize> = HashMap::new();
    for &poi in pois {
        let near = newest
            .get(&poi.category)
            .and_then(|&index| rows.get_mut(index))
            .filter(|row| {
                row.last()
                    .is_some_and(|last| poi.at_m.saturating_sub(last.at_m) <= row_m)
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

/// The number of the row of each POI of `pois`, by its key (`Poi::key`): the rows of every group
/// in the order of the track, from 1. The sheet, the boxes and the maps show the same number.
pub(crate) fn numbers<'a>(pois: &[&'a Poi], row_m: u32) -> HashMap<(&'a str, u32), usize> {
    rows(pois, row_m)
        .iter()
        .enumerate()
        .flat_map(|(index, row)| row.iter().map(move |poi| (poi.key(), index + 1)))
        .collect()
}

/// The shortest stretch without water that the box `Water gaps` lists, in metres. A bike rides
/// 15 km without water easily, so only a longer gap counts.
pub(crate) const fn gap_min_m(activity: Activity) -> u32 {
    match activity {
        Activity::Bike => 15_000,
        Activity::Hike | Activity::Fastpack => 5_000,
    }
}

/// One stretch without water in metres along the track. `first` runs from the start to the
/// first water, and `last` runs from the last water to the end. The box of the Routes tab and
/// the sheet name both ends with these marks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Gap {
    pub(crate) from_m: u32,
    pub(crate) to_m: u32,
    pub(crate) first: bool,
    pub(crate) last: bool,
}

/// The stretches without a water point along a track of `length_m`, in the order of the track:
/// from the start, from each POI of the group Water and to the end. The first stretch always
/// stays, because it gives the water to carry from the start. The last stretch stays too, because
/// it gives the water to carry to the end, for example to the train home. Water at the start or
/// at the end leaves no such stretch. The others need `min_m`. When none of them has `min_m`, the
/// longest of them stays, so the list shows the longest stretch between two water points.
pub(crate) fn water_gaps(pois: &[&Poi], length_m: u32, min_m: u32) -> Vec<Gap> {
    let mut stops: Vec<u32> = pois
        .iter()
        .filter(|poi| poi.category.group() == PoiGroup::Water)
        .map(|poi| poi.at_m.min(length_m))
        .collect();
    stops.extend([0, length_m]);
    stops.sort_unstable();
    let stretches: Vec<(u32, u32)> = stops
        .windows(2)
        .filter_map(|pair| Some((*pair.first()?, *pair.last()?)))
        .collect();
    let last_index = stretches.len().saturating_sub(1);
    // Without water, the one stretch is the whole track and no end of it is a water point.
    let watered = last_index > 0;
    let between = stretches.get(1..last_index).unwrap_or_default();
    let longest = between
        .iter()
        .filter(|(from, to)| to > from)
        .max_by_key(|(from, to)| to - from)
        .filter(|(from, to)| to - from < min_m)
        .copied();
    stretches
        .iter()
        .enumerate()
        .filter(|&(index, &(from, to))| {
            let end = index == 0 || index == last_index;
            (end && to > from) || to - from >= min_m || longest == Some((from, to))
        })
        .map(|(index, &(from_m, to_m))| Gap {
            from_m,
            to_m,
            first: watered && index == 0,
            last: watered && index == last_index,
        })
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
