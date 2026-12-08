//! The expression file of `osmium tags-filter`, pure. It comes from the tables of glisr: the POI
//! rules of `pois::categories`, the area tags of `areas::overpass` and the place kinds.

use crate::{areas::overpass, model::PoiCategory, pois::categories};

/// The values of `place` that the offline file keeps.
pub(crate) const PLACE_KINDS: [&str; 4] = ["city", "town", "village", "hamlet"];

/// One line per key: the POIs on nodes, ways and relations, the areas on ways and relations, the
/// places on nodes. The states do not come from OSM, so no `admin_level` line is here.
pub(crate) fn expressions() -> String {
    let pois = categories::filters(&PoiCategory::ALL)
        .into_iter()
        .map(|(key, values)| format!("nwr/{key}={}\n", values.join(",")));
    let areas = overpass::TAGS
        .iter()
        .map(|(key, value)| format!("wr/{key}={value}\n"));
    let places = format!("n/place={}\n", PLACE_KINDS.join(","));
    pois.chain(areas).chain([places]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_poi_rule_has_its_tag_in_the_filter() {
        let text = expressions();
        let lines: Vec<&str> = text.lines().collect();
        for (key, values) in categories::filters(&PoiCategory::ALL) {
            let line = lines
                .iter()
                .find(|line| line.starts_with(&format!("nwr/{key}=")))
                .unwrap_or_else(|| panic!("no line for {key}"));
            for value in values {
                assert!(
                    line.split('=')
                        .nth(1)
                        .unwrap()
                        .split(',')
                        .any(|found| found == value),
                    "{key}={value} is not in {line}"
                );
            }
        }
    }

    #[test]
    fn the_filter_asks_for_the_areas_and_the_places_and_no_states() {
        let text = expressions();
        assert!(text.contains("wr/boundary=national_park\n"), "{text}");
        assert!(text.contains("wr/boundary=protected_area\n"), "{text}");
        assert!(text.contains("wr/leisure=nature_reserve\n"), "{text}");
        assert!(
            text.ends_with("n/place=city,town,village,hamlet\n"),
            "{text}"
        );
        assert!(text.contains("nwr/denotation=natural_monument\n"), "{text}");
        assert!(!text.contains("admin_level"), "{text}");
    }
}
