use super::*;

/// A straight track to the east along 50° N, `km` long, one point per 100 m.
fn east(km: f64) -> Shape {
    let degrees = km * 1000.0 / (METRES_PER_DEGREE * 50_f64.to_radians().cos());
    let steps = usize::try_from(tuilibr::cells::round_to_u32(km * 10.0)).unwrap();
    let line = (0..=steps)
        .map(|step| Coordinate {
            latitude: 50.0,
            longitude: 10.0 + degrees * step as f64 / steps as f64,
        })
        .collect();
    Shape::new(vec![line], Vec::new())
}

/// The heights of the maps: smaller on the first page, under the head and the transport.
fn heights(index: usize) -> f64 {
    if index == 0 { 150.0 } else { 230.0 }
}

#[test]
fn a_short_track_takes_more_pages_only_until_its_maps_reach_the_finest_scale() {
    // 9 km on 190 mm are about 1:47,000: one page.
    assert_eq!(plan(&east(9.0), heights).len(), 1);
    // 12 km need two pages of 6 km.
    let sections = plan(&east(12.0), heights);
    assert_eq!(sections.len(), 2);
    assert!(
        (sections[1].to_m - 2.0 * sections[0].to_m).abs() < 1.0,
        "equal parts"
    );
}

#[test]
fn a_long_track_stops_at_the_page_limit() {
    assert_eq!(plan(&east(124.0), heights).len(), MAX_PAGES);
    assert_eq!(plan(&Shape::new(Vec::new(), Vec::new()), heights).len(), 1);
}

#[test]
fn the_last_section_keeps_its_end() {
    let section = Section {
        from_m: 0.0,
        to_m: 100.0,
    };
    assert!(section.holds(0.0, false));
    assert!(!section.holds(100.0, false));
    assert!(section.holds(100.0, true));
}

#[test]
fn a_short_section_gets_the_map_box_of_the_finest_scale() {
    let point = Coordinate {
        latitude: 50.0,
        longitude: 10.0,
    };
    let (south_west, north_east) = map_box(&[point], 100.0).unwrap();
    let (width, height) = extent_m(south_west, north_east);
    assert!((width - 9500.0).abs() < 1.0, "{width}");
    assert!((height - 5000.0).abs() < 1.0, "{height}");
    assert!(map_box(&[], 100.0).is_none());
    assert!((scale(&[south_west, north_east], 100.0) - FINEST_SCALE).abs() < 1.0);
    assert_eq!(scale(&[], 100.0), 0.0);
}
