//! The answers of the offline file for the reverse lookup and the place search. The web answers
//! only for what the offline data lacks, and only when `offline.network` is `fallback`.

use super::{plain, reverse::ClosestName, search::Hit};
use crate::{
    model::Coordinate,
    offline::{Source, read::Offline, states},
};

/// The farthest place that names a point.
const RADIUS_M: f64 = 10_000.0;

/// The most hits of a local search, as the picker shows them.
const HITS: usize = 10;

/// The closest place within `RADIUS_M` of `at`, with the state that holds the point. `None` when
/// the file does not cover `at`, has no place near it, or `at` lies in no state.
fn closest(offline: &Offline, at: Coordinate) -> Option<ClosestName> {
    if !offline.covers(at) {
        return None;
    }
    let places = offline
        .places_near(at, RADIUS_M)
        .inspect_err(|error| tracing::warn!("offline places: {error:#}"))
        .ok()?;
    // Inside the coverage but outside the states (another region of `offline.regions`): the web
    // answers, because the offline file gives no region.
    let state = states::at(at)?;
    Some(ClosestName {
        name: plain(places.into_iter().next()?.name),
        region: Some(state.name.to_owned()),
        country: Some(state.country.to_owned()),
    })
}

/// The final answer of the offline file for a reverse lookup. `None` means that the web must
/// answer. Without `offline`, the web always answers.
pub(crate) fn reverse(
    offline: Option<&Source>,
    latitude: f64,
    longitude: f64,
) -> Option<anyhow::Result<ClosestName>> {
    let source = offline?;
    let at = Coordinate {
        latitude,
        longitude,
    };
    if let Some(found) = source.open().and_then(|file| closest(&file, at)) {
        return Some(Ok(found));
    }
    (!source.network_allowed()).then(|| Err(anyhow::anyhow!("no place in the offline data")))
}

/// The places whose name starts with `text`, the largest first. The state of each place gives
/// the region and the country.
fn named(offline: &Offline, text: &str) -> Vec<Hit> {
    let places = offline
        .places_named(text, HITS)
        .inspect_err(|error| tracing::warn!("offline places: {error:#}"))
        .unwrap_or_default();
    places
        .into_iter()
        .map(|place| {
            let state = states::at(place.at);
            Hit {
                name: plain(place.name),
                region: state.map(|state| state.name.to_owned()),
                country: state.map(|state| state.country.to_owned()),
                country_code: None,
                latitude: place.at.latitude,
                longitude: place.at.longitude,
                timezone: None,
            }
        })
        .collect()
}

/// The local hits of a place search, and whether the geocoder must ask too. The geocoder asks
/// unless the network is off or a local name equals the text, so `Wien` finds Vienna and not
/// only Wienhausen.
pub(crate) fn search(offline: Option<&Source>, text: &str) -> (Vec<Hit>, bool) {
    let Some(source) = offline else {
        return (Vec::new(), true);
    };
    let text = text.trim();
    let hits = source.open().map_or_default(|file| named(&file, text));
    let exact = hits.iter().any(|hit| hit.name.eq_ignore_ascii_case(text));
    (hits, source.network_allowed() && !exact)
}

/// The local hits first, then the hits of the geocoder that no local hit names already.
pub(crate) fn merge(mut local: Vec<Hit>, web: Vec<Hit>) -> Vec<Hit> {
    let known = |hit: &Hit, other: &Hit| {
        hit.name.eq_ignore_ascii_case(&other.name)
            && (hit.latitude - other.latitude).abs() < 0.1
            && (hit.longitude - other.longitude).abs() < 0.1
    };
    let fresh: Vec<Hit> = web
        .into_iter()
        .filter(|hit| !local.iter().any(|other| known(hit, other)))
        .collect();
    local.extend(fresh);
    local
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        config::{Network, OfflineConfig},
        offline::{self, feature::Place},
        paths::Paths,
    };

    const POLY: &str =
        "test\n1\n 10.0 50.0\n 15.0 50.0\n 15.0 52.0\n 10.0 52.0\n 10.0 50.0\nEND\nEND\n";

    fn place(name: &str, latitude: f64, longitude: f64, population: i64) -> Place {
        Place {
            name: name.to_owned(),
            kind: "city".to_owned(),
            at: Coordinate {
                latitude,
                longitude,
            },
            population,
        }
    }

    /// A source over an invented file below `dir`, with `network` as the rule.
    fn source(dir: &tempfile::TempDir, network: Network) -> Source {
        let paths = Paths::below(dir.path());
        let places = vec![
            place("Leipzig", 51.34, 12.37, 600_000),
            place("Leipheim", 51.5, 13.0, 3_000),
            place("Abroad", 51.6, 14.98, 0),
        ];
        offline::write_test_file(&paths, places, POLY);
        let config = OfflineConfig {
            network,
            ..OfflineConfig::default()
        };
        Source::new(&paths, &config)
    }

    #[test]
    fn the_reverse_gives_the_closest_place_and_the_state() {
        let dir = tempfile::tempdir().unwrap();
        let source = source(&dir, Network::Never);
        let found = reverse(Some(&source), 51.35, 12.38).unwrap().unwrap();
        assert_eq!(found.name, "Leipzig");
        assert_eq!(found.region.as_deref(), Some("Sachsen"));
        assert_eq!(found.country.as_deref(), Some("Germany"));
    }

    #[test]
    fn a_point_in_no_state_is_for_the_network_rule() {
        let dir = tempfile::tempdir().unwrap();
        let never = source(&dir, Network::Never);
        // Inside the coverage, with a place within 10 km, but in Poland: no state.
        reverse(Some(&never), 51.6, 14.99).unwrap().unwrap_err();
        let other = tempfile::tempdir().unwrap();
        let fallback = source(&other, Network::Fallback);
        assert!(reverse(Some(&fallback), 51.6, 14.99).is_none());
    }

    #[test]
    fn outside_the_coverage_or_far_from_a_place_the_network_rule_decides() {
        let dir = tempfile::tempdir().unwrap();
        let never = source(&dir, Network::Never);
        let other = tempfile::tempdir().unwrap();
        let fallback = source(&other, Network::Fallback);
        // Paris: outside the coverage. Then 50.1 N, 10.1 E: covered, but no place within 10 km.
        for (latitude, longitude) in [(48.85, 2.35), (50.1, 10.1)] {
            reverse(Some(&never), latitude, longitude)
                .unwrap()
                .unwrap_err();
            assert!(reverse(Some(&fallback), latitude, longitude).is_none());
        }
        assert!(reverse(None, 51.35, 12.38).is_none());
    }

    #[test]
    fn a_missing_file_follows_the_network_rule() {
        let dir = tempfile::tempdir().unwrap();
        let config = OfflineConfig::default();
        let missing = Source::new(&Paths::below(dir.path()), &config);
        assert_eq!(
            reverse(Some(&missing), 51.0, 12.0).is_some(),
            !missing.network_allowed()
        );
    }

    #[test]
    fn the_search_lists_the_largest_place_first_with_its_state() {
        let dir = tempfile::tempdir().unwrap();
        let source = source(&dir, Network::Never);
        let (hits, web) = search(Some(&source), " leip ");
        let names: Vec<_> = hits.iter().map(|hit| hit.name.as_str()).collect();
        assert_eq!(names, ["Leipzig", "Leipheim"]);
        assert!(!web);
        assert_eq!(hits[0].region.as_deref(), Some("Sachsen"));
        assert_eq!(hits[0].country.as_deref(), Some("Germany"));
        assert_eq!(hits[0].coordinates(), "51.3400, 12.3700");
    }

    #[test]
    fn the_geocoder_asks_too_unless_the_network_is_off_or_a_name_is_exact() {
        let never = tempfile::tempdir().unwrap();
        let fallback = tempfile::tempdir().unwrap();
        let never = source(&never, Network::Never);
        let fallback = source(&fallback, Network::Fallback);
        assert_eq!(search(Some(&never), "Zzz"), (Vec::new(), false));
        assert_eq!(search(Some(&fallback), "Zzz"), (Vec::new(), true));
        assert!(search(Some(&fallback), "Leip").1);
        assert!(!search(Some(&fallback), "leipzig").1);
        assert_eq!(search(None, "Leip"), (Vec::new(), true));
    }

    #[test]
    fn the_merge_drops_a_web_hit_that_a_local_hit_names() {
        let dir = tempfile::tempdir().unwrap();
        let source = source(&dir, Network::Fallback);
        let local = search(Some(&source), "Leipzig").0;
        let hit = |name: &str, latitude: f64| Hit {
            name: name.to_owned(),
            latitude,
            longitude: 12.37,
            ..local[0].clone()
        };
        let web = vec![
            hit("leipzig", 51.341),
            hit("Leipzig", 40.0),
            hit("Wien", 48.2),
        ];
        let names: Vec<_> = merge(local, web).iter().map(|hit| hit.latitude).collect();
        assert_eq!(names, [51.34, 40.0, 48.2]);
    }
}
