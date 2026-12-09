use super::*;
use crate::model::Coordinate;

/// An invented POI of `category` at the metre `at_m`, with `tags`.
fn poi(category: PoiCategory, at_m: u32, tags: &[(&str, &str)]) -> Poi {
    Poi {
        osm_id: format!("node/{at_m}"),
        category,
        name: None,
        at: Coordinate {
            latitude: 50.0,
            longitude: 10.0,
        },
        at_m,
        off_m: 40,
        opening_hours: None,
        tags: tags
            .iter()
            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
            .collect(),
    }
}

fn texts(facts: &[Fact]) -> Vec<String> {
    facts
        .iter()
        .map(|fact| format!("{}: {}", fact.label, fact.value))
        .collect()
}

#[test]
fn the_fetch_keeps_only_the_tags_of_the_popup() {
    let tags: HashMap<String, String> = [
        ("drinking_water", "yes"),
        ("amenity", "drinking_water"),
        ("website", "https://example.org/tap"),
    ]
    .into_iter()
    .map(|(key, value)| (key.to_owned(), value.to_owned()))
    .collect();
    let kept = kept(&tags);
    assert_eq!(
        kept.keys().map(String::as_str).collect::<Vec<_>>(),
        ["drinking_water", "website"]
    );
}

#[test]
fn the_opening_hours_show_one_rule_per_line() {
    let mut bakery = poi(PoiCategory::Bakery, 1_000, &[]);
    bakery.opening_hours = Some("Mo-Fr 07:00-18:00; Sa 07:00-12:00;".to_owned());
    assert_eq!(
        texts(&facts(&bakery, &[], &[])),
        ["open: Mo-Fr 07:00-18:00", ": Sa 07:00-12:00"]
    );
}

#[test]
fn the_tags_show_in_words_and_a_website_shows_its_host() {
    let shelter = poi(
        PoiCategory::Shelter,
        0,
        &[
            ("shelter_type", "lean_to"),
            ("fireplace", "yes"),
            ("website", "https://www.example.org/hut?id=3"),
            ("contact:website", "https://other.example.org"),
            ("ele", "512"),
            ("height", "about 20"),
            ("cuisine", "german;regional"),
        ],
    );
    assert_eq!(
        texts(&facts(&shelter, &[], &[])),
        [
            "shelter: lean to",
            "fireplace: yes",
            "cuisine: german, regional",
            "elevation: 512 m",
            "height: about 20",
            "website: example.org",
        ]
    );
    assert_eq!(
        website(&shelter).as_deref(),
        Some("https://www.example.org/hut?id=3")
    );
    let only_contact = poi(
        PoiCategory::Cafe,
        0,
        &[("contact:website", "https://cafe.example")],
    );
    assert_eq!(
        website(&only_contact).as_deref(),
        Some("https://cafe.example")
    );
    let bare = poi(PoiCategory::Cafe, 0, &[("website", "www.cafe.example")]);
    assert_eq!(website(&bare).as_deref(), Some("https://www.cafe.example"));
    assert_eq!(
        texts(&facts(&only_contact, &[], &[])),
        ["website: cafe.example"]
    );
    assert_eq!(osm_url(&shelter), "https://www.openstreetmap.org/node/0");
}

#[test]
fn a_list_of_websites_opens_the_first_and_an_empty_value_opens_none() {
    let site = |value| website(&poi(PoiCategory::Cafe, 0, &[("website", value)]));
    assert_eq!(
        site(" a.example ; https://b.example").as_deref(),
        Some("https://a.example")
    );
    assert_eq!(
        site("https://a.example;b.example").as_deref(),
        Some("https://a.example")
    );
    assert_eq!(site(" ;b.example").as_deref(), Some("https://b.example"));
    assert_eq!(site(" ; "), None);
    assert_eq!(site(""), None);
    let listed = poi(
        PoiCategory::Cafe,
        0,
        &[("website", "https://a.example/menu;b.example")],
    );
    assert_eq!(texts(&facts(&listed, &[], &[])), ["website: a.example"]);
}

#[test]
fn the_track_elevation_is_linear_between_the_points_of_the_series() {
    let series = [(0.0, 300.0), (900.0, 350.0), (1_200.0, 380.0)];
    assert_eq!(elevation_at(&series, 900), Some(350.0));
    assert_eq!(elevation_at(&series, 1_050), Some(365.0));
    assert_eq!(elevation_at(&series, 5_000), Some(380.0));
    assert_eq!(elevation_at(&[], 5_000), None);
    let peak = poi(PoiCategory::Peak, 1_100, &[]);
    assert_eq!(texts(&facts(&peak, &[], &series)), ["track at: 370 m"]);
}

#[test]
fn the_next_water_is_the_nearest_water_point_ahead() {
    let behind = poi(PoiCategory::Spring, 500, &[]);
    let here = poi(PoiCategory::DrinkingWater, 2_000, &[]);
    let food = poi(PoiCategory::Bakery, 3_000, &[]);
    let far = poi(PoiCategory::Cemetery, 9_000, &[]);
    let near = poi(PoiCategory::WaterTap, 8_100, &[]);
    let pois = [&behind, &here, &food, &far, &near];
    assert_eq!(texts(&facts(&here, &pois, &[])), ["next water: +6.1 km"]);
    assert_eq!(next_water(&pois, &far), None);
}

#[test]
fn the_water_gaps_run_from_the_start_through_each_water_point_to_the_end() {
    let spring = poi(PoiCategory::Spring, 7_000, &[]);
    let bakery = poi(PoiCategory::Bakery, 12_000, &[]);
    let tap = poi(PoiCategory::WaterTap, 10_000, &[]);
    let fuel = poi(PoiCategory::Fuel, 24_000, &[]);
    let pois = [&fuel, &spring, &bakery, &tap];
    // 0–7 km, 10–24 km and 24–30 km. The 3 km from the spring to the tap are no gap, and the
    // bakery is no water.
    assert_eq!(
        spans(&water_gaps(&pois, 30_000, 5_000)),
        [(0, 7_000), (10_000, 24_000), (24_000, 30_000)]
    );
    assert_eq!(spans(&water_gaps(&[], 30_000, 5_000)), [(0, 30_000)]);
    assert_eq!(spans(&water_gaps(&[], 4_000, 5_000)), [(0, 4_000)]);
    // The first stretch stays below 5 km: it is the water to carry from the start.
    let near = poi(PoiCategory::Spring, 1_500, &[]);
    assert_eq!(
        spans(&water_gaps(&[&near, &tap], 30_000, 5_000)),
        [(0, 1_500), (1_500, 10_000), (10_000, 30_000)]
    );
    // The last stretch stays below the minimum too: it is the water to carry to the end. A bike
    // trip lists a gap of 15 km or more between them: 10–28 km.
    let end = poi(PoiCategory::Fuel, 28_000, &[]);
    assert_eq!(
        spans(&water_gaps(
            &[&spring, &tap, &end],
            30_000,
            gap_min_m(Activity::Bike)
        )),
        [(0, 7_000), (10_000, 28_000), (28_000, 30_000)]
    );
    // Without a gap of the minimum between the first and the last stretch, the longest one stays:
    // 10–24 km on a bike trip, and 7–10 km and 24–28 km do not.
    assert_eq!(
        spans(&water_gaps(
            &[&spring, &tap, &fuel, &end],
            30_000,
            gap_min_m(Activity::Bike)
        )),
        [(0, 7_000), (10_000, 24_000), (28_000, 30_000)]
    );
    // A water point at the end leaves no stretch after it, so no stretch is the last water.
    let last = poi(PoiCategory::WaterTap, 30_000, &[]);
    let gaps = water_gaps(&[&tap, &last], 30_000, 5_000);
    assert_eq!(spans(&gaps), [(0, 10_000), (10_000, 30_000)]);
    assert_eq!(marks(&gaps), [(true, false), (false, false)]);
    // A water point at the start leaves no stretch before it, so no stretch is the first water.
    let start = poi(PoiCategory::WaterTap, 0, &[]);
    let gaps = water_gaps(&[&start, &tap], 30_000, 5_000);
    assert_eq!(spans(&gaps), [(0, 10_000), (10_000, 30_000)]);
    assert_eq!(marks(&gaps), [(false, false), (false, true)]);
    // Without water, the whole track is one stretch without a mark.
    assert_eq!(marks(&water_gaps(&[], 30_000, 5_000)), [(false, false)]);
}

/// The metres of each stretch.
fn spans(gaps: &[Gap]) -> Vec<(u32, u32)> {
    gaps.iter().map(|gap| (gap.from_m, gap.to_m)).collect()
}

/// The marks `first` and `last` of each stretch.
fn marks(gaps: &[Gap]) -> Vec<(bool, bool)> {
    gaps.iter().map(|gap| (gap.first, gap.last)).collect()
}

#[test]
fn the_pois_of_one_category_near_each_other_share_a_row() {
    let first = poi(PoiCategory::Restaurant, 1_000, &[]);
    let cafe = poi(PoiCategory::Cafe, 1_100, &[]);
    let second = poi(PoiCategory::Restaurant, 1_250, &[]);
    let third = poi(PoiCategory::Restaurant, 1_500, &[]);
    let far = poi(PoiCategory::Restaurant, 2_000, &[]);
    let all = [&first, &cafe, &second, &third, &far];
    let rows = rows(&all, row_m(Activity::Hike));
    let ids: Vec<Vec<&str>> = rows
        .iter()
        .map(|row| row.iter().map(|poi| poi.osm_id.as_str()).collect())
        .collect();
    // The chain 1000, 1250, 1500 joins across the cafe, and 2000 lies 500 m after 1500.
    assert_eq!(
        ids,
        [
            vec!["node/1000", "node/1250", "node/1500"],
            vec!["node/1100"],
            vec!["node/2000"],
        ]
    );
    assert!(super::rows(&[], 300).is_empty());
    // A bike trip groups within 1 km, so 2000 joins the chain.
    assert_eq!(super::rows(&all, row_m(Activity::Bike)).len(), 2);
}

#[test]
fn a_trip_shows_water_named_shops_and_sights_and_restaurants_only_in_a_group() {
    let named = |category, tags: &[(&str, &str)]| Poi {
        name: Some("Linde".to_owned()),
        ..poi(category, 1_000, tags)
    };
    let wikipedia = [("wikipedia", "de:Burg Linde")];
    let solo = |activity, poi: &Poi| shows(activity, false, poi);
    for activity in Activity::ALL {
        // Water shows also without a name.
        assert!(solo(activity, &poi(PoiCategory::WaterTap, 1_000, &[])));
        assert!(solo(activity, &poi(PoiCategory::Spring, 1_000, &[])));
        assert!(solo(activity, &named(PoiCategory::Bakery, &[])));
        assert!(!solo(activity, &poi(PoiCategory::Supermarket, 1_000, &[])));
        assert!(solo(activity, &named(PoiCategory::TrainStation, &[])));
        assert!(solo(activity, &named(PoiCategory::Castle, &wikipedia)));
        assert!(!solo(
            activity,
            &poi(PoiCategory::Castle, 1_000, &wikipedia)
        ));
        // A restaurant shows only with a name on a group trip.
        let restaurant = named(PoiCategory::Restaurant, &[]);
        assert!(!solo(activity, &restaurant));
        assert!(shows(activity, true, &restaurant));
        assert!(!shows(
            activity,
            true,
            &poi(PoiCategory::Restaurant, 1_000, &[])
        ));
    }
    // A sight on a bike trip needs a Wikipedia article, on foot a name.
    let castle = named(PoiCategory::Castle, &[]);
    assert!(!solo(Activity::Bike, &castle));
    assert!(solo(Activity::Hike, &castle) && solo(Activity::Fastpack, &castle));
    // A shelter shows on foot, also without a name, and never on a bike trip.
    let shelter = poi(PoiCategory::Shelter, 1_000, &[]);
    assert!(solo(Activity::Hike, &shelter) && solo(Activity::Fastpack, &shelter));
    assert!(!solo(
        Activity::Bike,
        &named(PoiCategory::TrekkingSite, &[])
    ));
}

#[test]
fn each_row_has_one_number_along_the_track_over_all_groups() {
    // Two taps 100 m apart share a row, the bakery between them has its own row.
    let first_tap = poi(PoiCategory::WaterTap, 1_000, &[]);
    let bakery = poi(PoiCategory::Bakery, 1_050, &[]);
    let second_tap = poi(PoiCategory::WaterTap, 1_100, &[]);
    let spring = poi(PoiCategory::Spring, 9_000, &[]);
    let numbers = numbers(&[&first_tap, &bakery, &second_tap, &spring], 300);
    assert_eq!(numbers[&("node/1000", 1_000)], 1);
    assert_eq!(
        numbers[&("node/1100", 1_100)],
        1,
        "the second tap shares the row"
    );
    assert_eq!(numbers[&("node/1050", 1_050)], 2);
    assert_eq!(numbers[&("node/9000", 9_000)], 3);
    assert!(super::numbers(&[], 300).is_empty());
    // A trail that passes the spring twice gives each pass its own row and number.
    let again = Poi {
        at_m: 17_000,
        ..spring.clone()
    };
    let numbers = super::numbers(&[&first_tap, &spring, &again], 300);
    assert_eq!(numbers[&("node/9000", 9_000)], 2);
    assert_eq!(numbers[&("node/9000", 17_000)], 3);
}
