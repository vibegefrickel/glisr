//! The OSM tags of each POI category, pure. The query asks for the tags of the categories of the
//! config, grouped by key. The answer can hold an element with more than one wanted tag: the
//! first category of the config with a matching rule takes it.

use std::collections::HashMap;

use crate::model::PoiCategory;

/// One tag that marks a category. When `also` is not empty, one of its tags must match too.
/// No tag of `not` can match.
struct Rule {
    key: &'static str,
    value: &'static str,
    also: &'static [(&'static str, &'static str)],
    not: &'static [(&'static str, &'static str)],
}

/// A rule without an extra tag.
const fn tag(key: &'static str, value: &'static str) -> Rule {
    Rule {
        key,
        value,
        also: &[],
        not: &[],
    }
}

/// The rules of every category, in the order of `PoiCategory::ALL`.
const RULES: [(PoiCategory, Rule); 12] = [
    (PoiCategory::Supermarket, tag("shop", "supermarket")),
    (PoiCategory::Bakery, tag("shop", "bakery")),
    (PoiCategory::DrinkingWater, tag("amenity", "drinking_water")),
    (PoiCategory::WaterTap, tag("man_made", "water_tap")),
    (PoiCategory::WaterTap, tag("amenity", "water_point")),
    (PoiCategory::Cemetery, tag("landuse", "cemetery")),
    (PoiCategory::Cemetery, tag("amenity", "grave_yard")),
    (PoiCategory::TrainStation, tag("railway", "station")),
    (PoiCategory::TrainStation, tag("railway", "halt")),
    // The shelter of a bus or a tram stop is the most frequent shelter in a town.
    (
        PoiCategory::Shelter,
        Rule {
            not: &[("shelter_type", "public_transport")],
            ..tag("amenity", "shelter")
        },
    ),
    (PoiCategory::Shelter, tag("tourism", "wilderness_hut")),
    (
        PoiCategory::TrekkingSite,
        Rule {
            key: "tourism",
            value: "camp_site",
            also: &[("backcountry", "yes"), ("camp_site", "basic")],
            not: &[],
        },
    ),
];

/// The rules of `category`.
fn rules(category: PoiCategory) -> impl Iterator<Item = &'static Rule> {
    RULES
        .iter()
        .filter(move |(owner, _)| *owner == category)
        .map(|(_, rule)| rule)
}

/// The values of each key that the query asks for, the keys in the order of `categories`.
pub(crate) fn filters(categories: &[PoiCategory]) -> Vec<(&'static str, Vec<&'static str>)> {
    let mut filters: Vec<(&'static str, Vec<&'static str>)> = Vec::new();
    for rule in categories.iter().flat_map(|&category| rules(category)) {
        match filters.iter_mut().find(|(key, _)| *key == rule.key) {
            Some((_, values)) if values.contains(&rule.value) => {}
            Some((_, values)) => values.push(rule.value),
            None => filters.push((rule.key, vec![rule.value])),
        }
    }
    filters
}

/// The first category of `categories` that the tags of an element match.
pub(crate) fn category_of(
    tags: &HashMap<String, String>,
    categories: &[PoiCategory],
) -> Option<PoiCategory> {
    let has = |key: &str, value: &str| tags.get(key).is_some_and(|found| found == value);
    categories.iter().copied().find(|&category| {
        rules(category).any(|rule| {
            has(rule.key, rule.value)
                && (rule.also.is_empty() || rule.also.iter().any(|&(key, value)| has(key, value)))
                && !rule.not.iter().any(|&(key, value)| has(key, value))
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tags(pairs: &[(&str, &str)]) -> HashMap<String, String> {
        pairs
            .iter()
            .map(|&(key, value)| (key.to_owned(), value.to_owned()))
            .collect()
    }

    #[test]
    fn the_default_categories_group_their_tags_by_key() {
        assert_eq!(
            filters(&PoiCategory::ALL),
            [
                ("shop", vec!["supermarket", "bakery"]),
                (
                    "amenity",
                    vec!["drinking_water", "water_point", "grave_yard", "shelter"]
                ),
                ("man_made", vec!["water_tap"]),
                ("landuse", vec!["cemetery"]),
                ("railway", vec!["station", "halt"]),
                ("tourism", vec!["wilderness_hut", "camp_site"]),
            ]
        );
        assert!(filters(&[]).is_empty());
        assert_eq!(
            filters(&[PoiCategory::Bakery, PoiCategory::Bakery]),
            [("shop", vec!["bakery"])]
        );
    }

    #[test]
    fn an_element_takes_the_first_matching_category_of_the_config() {
        let both = tags(&[("shop", "bakery"), ("amenity", "drinking_water")]);
        let order = [PoiCategory::DrinkingWater, PoiCategory::Bakery];
        assert_eq!(category_of(&both, &order), Some(PoiCategory::DrinkingWater));
        assert_eq!(
            category_of(&both, &[PoiCategory::Bakery]),
            Some(PoiCategory::Bakery)
        );
        let point = tags(&[("amenity", "water_point")]);
        assert_eq!(
            category_of(&point, &PoiCategory::ALL),
            Some(PoiCategory::WaterTap)
        );
        assert_eq!(category_of(&point, &[PoiCategory::Bakery]), None);
    }

    #[test]
    fn the_shelter_of_a_bus_stop_is_no_shelter() {
        let wanted = [PoiCategory::Shelter];
        let stop = tags(&[("amenity", "shelter"), ("shelter_type", "public_transport")]);
        assert_eq!(category_of(&stop, &wanted), None);
        let hut = tags(&[("amenity", "shelter"), ("shelter_type", "basic_hut")]);
        assert_eq!(category_of(&hut, &wanted), Some(PoiCategory::Shelter));
    }

    #[test]
    fn a_trekking_site_needs_a_basic_or_backcountry_camp_site() {
        let wanted = [PoiCategory::TrekkingSite];
        let camping = tags(&[("tourism", "camp_site")]);
        assert_eq!(category_of(&camping, &wanted), None);
        for (key, value) in [("backcountry", "yes"), ("camp_site", "basic")] {
            let site = tags(&[("tourism", "camp_site"), (key, value)]);
            assert_eq!(category_of(&site, &wanted), Some(PoiCategory::TrekkingSite));
        }
    }

    #[test]
    fn a_plain_rule_has_no_extra_tag_and_no_exclusion() {
        let rule = tag("shop", "bakery");
        assert_eq!((rule.key, rule.value), ("shop", "bakery"));
        assert!(rule.also.is_empty() && rule.not.is_empty());
    }
}
