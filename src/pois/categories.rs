//! The OSM tags of each POI category, pure. The query asks for the tags of the categories of the
//! config, grouped by key. The answer can hold an element with more than one wanted tag: the
//! first category of the config with a matching rule takes it.

use std::collections::HashMap;

use crate::model::PoiCategory;

/// One tag that marks a category. When `also` is not empty, one of its tags must match too.
/// No tag of `not` can match. When `needs` is not empty, the element has one of its keys with
/// any value. The query asks by `key` and `value` only, and the answer drops what fails the rest.
struct Rule {
    key: &'static str,
    value: &'static str,
    also: &'static [(&'static str, &'static str)],
    not: &'static [(&'static str, &'static str)],
    needs: &'static [&'static str],
}

/// A rule without an extra tag.
const fn tag(key: &'static str, value: &'static str) -> Rule {
    Rule {
        key,
        value,
        also: &[],
        not: &[],
        needs: &[],
    }
}

/// The rules of every category, in the order of `PoiCategory::ALL`.
const RULES: [(PoiCategory, Rule); 25] = [
    (PoiCategory::Supermarket, tag("shop", "supermarket")),
    (PoiCategory::Bakery, tag("shop", "bakery")),
    (PoiCategory::Fuel, tag("amenity", "fuel")),
    (PoiCategory::LateShop, tag("shop", "convenience")),
    (PoiCategory::LateShop, tag("shop", "kiosk")),
    (PoiCategory::Restaurant, tag("amenity", "restaurant")),
    (PoiCategory::Cafe, tag("amenity", "cafe")),
    (PoiCategory::DrinkingWater, tag("amenity", "drinking_water")),
    (PoiCategory::WaterTap, tag("man_made", "water_tap")),
    (PoiCategory::WaterTap, tag("amenity", "water_point")),
    (PoiCategory::Spring, tag("natural", "spring")),
    (PoiCategory::Cemetery, tag("landuse", "cemetery")),
    (PoiCategory::Cemetery, tag("amenity", "grave_yard")),
    // A viewpoint without a name is mostly a bench with a view.
    (
        PoiCategory::Viewpoint,
        Rule {
            needs: &["name"],
            ..tag("tourism", "viewpoint")
        },
    ),
    (PoiCategory::Castle, tag("historic", "castle")),
    (PoiCategory::Ruins, tag("historic", "ruins")),
    (PoiCategory::Monument, tag("historic", "monument")),
    // The query asks for the natural monuments, not for every tree: a town maps thousands of
    // street trees.
    (
        PoiCategory::OldTree,
        Rule {
            also: &[("natural", "tree")],
            ..tag("denotation", "natural_monument")
        },
    ),
    // Only a notable peak: a rock region maps every rock tower as a peak, and the profile shows
    // the summits.
    (
        PoiCategory::Peak,
        Rule {
            needs: &["wikipedia", "wikidata"],
            ..tag("natural", "peak")
        },
    ),
    (PoiCategory::Attraction, tag("tourism", "attraction")),
    (PoiCategory::TrainStation, tag("railway", "station")),
    (PoiCategory::TrainStation, tag("railway", "halt")),
    // The shelter of a bus or a tram stop is the most frequent shelter in a town. A field
    // shelter is for livestock, and a sun shelter or a changing room keeps no rain off.
    (
        PoiCategory::Shelter,
        Rule {
            not: &[
                ("shelter_type", "public_transport"),
                ("shelter_type", "field_shelter"),
                ("shelter_type", "sun_shelter"),
                ("shelter_type", "changing_rooms"),
            ],
            ..tag("amenity", "shelter")
        },
    ),
    (PoiCategory::Shelter, tag("tourism", "wilderness_hut")),
    (
        PoiCategory::TrekkingSite,
        Rule {
            also: &[("backcountry", "yes"), ("camp_site", "basic")],
            ..tag("tourism", "camp_site")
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
                && (rule.needs.is_empty() || rule.needs.iter().any(|key| tags.contains_key(*key)))
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::PoiGroup;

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
                (
                    "shop",
                    vec!["supermarket", "bakery", "convenience", "kiosk"]
                ),
                (
                    "amenity",
                    vec![
                        "fuel",
                        "restaurant",
                        "cafe",
                        "drinking_water",
                        "water_point",
                        "grave_yard",
                        "shelter"
                    ]
                ),
                ("man_made", vec!["water_tap"]),
                ("natural", vec!["spring", "peak"]),
                ("landuse", vec!["cemetery"]),
                (
                    "tourism",
                    vec!["viewpoint", "attraction", "wilderness_hut", "camp_site"]
                ),
                ("historic", vec!["castle", "ruins", "monument"]),
                ("denotation", vec!["natural_monument"]),
                ("railway", vec!["station", "halt"]),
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
    fn each_new_tag_gives_its_category() {
        let cases = [
            (("shop", "convenience"), PoiCategory::LateShop),
            (("shop", "kiosk"), PoiCategory::LateShop),
            (("amenity", "restaurant"), PoiCategory::Restaurant),
            (("amenity", "cafe"), PoiCategory::Cafe),
            (("amenity", "fuel"), PoiCategory::Fuel),
            (("tourism", "attraction"), PoiCategory::Attraction),
            (("historic", "castle"), PoiCategory::Castle),
            (("historic", "ruins"), PoiCategory::Ruins),
            (("historic", "monument"), PoiCategory::Monument),
        ];
        for ((key, value), category) in cases {
            let element = tags(&[(key, value)]);
            assert_eq!(category_of(&element, &PoiCategory::ALL), Some(category));
        }
        for unwanted in [("historic", "memorial"), ("historic", "wayside_cross")] {
            assert_eq!(category_of(&tags(&[unwanted]), &PoiCategory::ALL), None);
        }
    }

    #[test]
    fn every_spring_is_water_also_without_drinking_water() {
        for spring in [
            tags(&[("natural", "spring")]),
            tags(&[("natural", "spring"), ("drinking_water", "yes")]),
            tags(&[("natural", "spring"), ("drinking_water", "no")]),
        ] {
            assert_eq!(
                category_of(&spring, &PoiCategory::ALL),
                Some(PoiCategory::Spring)
            );
        }
    }

    #[test]
    fn an_old_tree_needs_the_natural_monument() {
        let monument = tags(&[("natural", "tree"), ("denotation", "natural_monument")]);
        assert_eq!(
            category_of(&monument, &PoiCategory::ALL),
            Some(PoiCategory::OldTree)
        );
        for other in [
            tags(&[("natural", "tree")]),
            tags(&[("natural", "tree"), ("denotation", "avenue")]),
            tags(&[("natural", "stone"), ("denotation", "natural_monument")]),
        ] {
            assert_eq!(category_of(&other, &PoiCategory::ALL), None);
        }
    }

    #[test]
    fn the_order_of_the_config_decides_an_element_with_two_categories() {
        let market = tags(&[("shop", "supermarket"), ("amenity", "drinking_water")]);
        let category = category_of(&market, &PoiCategory::ALL);
        assert_eq!(category, Some(PoiCategory::Supermarket));
        assert_eq!(category.map(PoiCategory::group), Some(PoiGroup::Food));
        let castle = tags(&[("historic", "castle"), ("tourism", "attraction")]);
        assert_eq!(
            category_of(&castle, &PoiCategory::ALL),
            Some(PoiCategory::Castle)
        );
        let station = tags(&[("amenity", "fuel"), ("shop", "convenience")]);
        let category = category_of(&station, &PoiCategory::ALL);
        assert_eq!(category.map(PoiCategory::group), Some(PoiGroup::Water));
        let shelter = tags(&[
            ("amenity", "shelter"),
            ("tourism", "viewpoint"),
            ("name", "Hohe Warte"),
        ]);
        assert_eq!(
            category_of(&shelter, &PoiCategory::ALL),
            Some(PoiCategory::Viewpoint)
        );
    }

    #[test]
    fn a_plain_rule_has_no_extra_tag_and_no_exclusion() {
        let rule = tag("shop", "bakery");
        assert_eq!((rule.key, rule.value), ("shop", "bakery"));
        assert!(rule.also.is_empty() && rule.not.is_empty() && rule.needs.is_empty());
    }

    #[test]
    fn a_peak_needs_a_wiki_tag_and_a_viewpoint_a_name() {
        let all = &PoiCategory::ALL;
        assert_eq!(category_of(&tags(&[("natural", "peak")]), all), None);
        for wiki in ["wikipedia", "wikidata"] {
            let peak = tags(&[("natural", "peak"), (wiki, "Q1")]);
            assert_eq!(category_of(&peak, all), Some(PoiCategory::Peak));
        }
        assert_eq!(category_of(&tags(&[("tourism", "viewpoint")]), all), None);
        let named = tags(&[("tourism", "viewpoint"), ("name", "Hohe Warte")]);
        assert_eq!(category_of(&named, all), Some(PoiCategory::Viewpoint));
    }

    #[test]
    fn a_shelter_for_livestock_sun_or_changing_is_no_shelter() {
        let wanted = [PoiCategory::Shelter];
        for kind in ["field_shelter", "sun_shelter", "changing_rooms"] {
            let shelter = tags(&[("amenity", "shelter"), ("shelter_type", kind)]);
            assert_eq!(category_of(&shelter, &wanted), None, "{kind}");
        }
        let picnic = tags(&[("amenity", "shelter"), ("shelter_type", "picnic_shelter")]);
        assert_eq!(category_of(&picnic, &wanted), Some(PoiCategory::Shelter));
    }
}
