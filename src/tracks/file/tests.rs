//! The GPX files of the fixtures: the read, the name, the source, the elevations and the append.

use super::*;

const PLANNED: &str = include_str!("../fixtures/planned.gpx");
const DAY_ONE: &str = include_str!("../fixtures/tracked_day1.gpx");
const DAY_TWO: &str = include_str!("../fixtures/tracked_day2.gpx");
const DAYS: &str = include_str!("../fixtures/tracked_days.gpx");
const NO_ELEVATION: &str = include_str!("../fixtures/no_elevation.gpx");

fn parsed(text: &str) -> Gpx {
    read(text.as_bytes()).unwrap()
}

#[test]
fn a_track_gives_its_segment_with_elevations_and_times() {
    let segments = segments(&parsed(DAY_ONE));
    assert_eq!(segments.len(), 1);
    assert_eq!(segments[0].len(), 5);
    let first = segments[0][0];
    assert_eq!(first.coordinate.latitude, 50.9005);
    assert_eq!(first.coordinate.longitude, 10.3005);
    assert_eq!(first.elevation, Some(301.0));
    assert_eq!(first.time, Some("2026-05-18T07:00:00Z".parse().unwrap()));
}

#[test]
fn a_route_counts_as_one_segment() {
    let segments = segments(&parsed(NO_ELEVATION));
    assert_eq!(segments.len(), 1);
    assert_eq!(segments[0].len(), 3);
    assert!(segments[0].iter().all(|point| point.elevation.is_none()));
}

#[test]
fn a_file_without_points_and_a_file_that_is_no_gpx_are_errors() {
    let empty = r#"<?xml version="1.0"?><gpx xmlns="http://www.topografix.com/GPX/1/1" version="1.1" creator="x"></gpx>"#;
    let error = read(empty.as_bytes()).unwrap_err();
    assert!(error.to_string().contains("no track point"), "{error}");
    read(b"not a gpx file").unwrap_err();
}

#[test]
fn the_name_comes_from_the_metadata_then_the_track() {
    assert_eq!(name(&parsed(DAY_ONE)).as_deref(), Some("Day 1"));
    assert_eq!(
        name(&parsed(PLANNED)).as_deref(),
        Some("Example Ridge Trail")
    );
    let mut nameless = parsed(PLANNED);
    nameless.tracks[0].name = Some("  ".to_owned());
    assert_eq!(name(&nameless), None);
}

#[test]
fn a_name_loses_its_control_characters() {
    let mut gpx = parsed(DAY_ONE);
    gpx.metadata.as_mut().unwrap().name = Some("Bad\u{1b}[31m\nName".to_owned());
    assert_eq!(name(&gpx).as_deref(), Some("Bad [31m Name"));
    gpx.metadata.as_mut().unwrap().name = Some("\u{1b}\n".to_owned());
    assert_eq!(name(&gpx).as_deref(), Some("Day 1"));
    let text = include_str!("../fixtures/newline_name.gpx");
    assert_eq!(name(&parsed(text)).as_deref(), Some("Bad Name"));
    gpx.metadata.as_mut().unwrap().name = Some("Kelten\nErlebnisweg".to_owned());
    assert_eq!(name(&gpx).as_deref(), Some("Kelten Erlebnisweg"));
    gpx.metadata.as_mut().unwrap().name = Some(" \tA \r\n\u{a0} B\t ".to_owned());
    assert_eq!(name(&gpx).as_deref(), Some("A B"));
}

#[test]
fn the_creator_gives_the_source() {
    assert_eq!(source(&parsed(PLANNED)), TrackSource::Brouter);
    assert_eq!(source(&parsed(NO_ELEVATION)), TrackSource::Outdooractive);
    assert_eq!(source(&parsed(DAY_ONE)), TrackSource::Other);
    assert_eq!(TrackSource::of_creator(None), TrackSource::Other);
}

#[test]
fn the_missing_elevations_fill_in_their_order_and_survive_the_write() {
    let mut gpx = parsed(NO_ELEVATION);
    let missing = missing_elevations(&gpx);
    assert_eq!(missing.len(), 3);
    assert_eq!(missing[1].latitude, 47.51);
    fill_elevations(&mut gpx, &[Some(700.0), Some(710.0), Some(720.0)]);
    assert!(missing_elevations(&gpx).is_empty());
    let again = read(&write(&gpx).unwrap()).unwrap();
    let elevations: Vec<_> = segments(&again)[0]
        .iter()
        .map(|point| point.elevation)
        .collect();
    assert_eq!(elevations, [Some(700.0), Some(710.0), Some(720.0)]);
}

#[test]
fn a_file_of_an_unknown_version_goes_out_as_gpx_1_1() {
    let mut gpx = parsed(PLANNED);
    gpx.version = GpxVersion::Unknown;
    let text = String::from_utf8(write(&gpx).unwrap()).unwrap();
    assert!(text.contains(r#"version="1.1""#), "{text}");
}

#[test]
fn an_append_sorts_the_segments_by_their_first_time() {
    // The second day comes first, so the sort must put the first day in front.
    let joined = append(parsed(DAY_TWO), parsed(DAY_ONE));
    assert_eq!(joined.tracks.len(), 1);
    let segments = segments(&joined);
    assert_eq!(segments.len(), 2);
    assert_eq!(segments[0][0].coordinate.latitude, 50.9005);
    assert_eq!(segments[1][0].coordinate.latitude, 50.915);
}

#[test]
fn a_segment_without_a_time_goes_last() {
    let joined = append(parsed(PLANNED), parsed(DAY_TWO));
    let segments = segments(&joined);
    assert_eq!(segments[0][0].coordinate.latitude, 50.915);
    assert_eq!(segments[1][0].coordinate.latitude, 50.9);
}

#[test]
fn an_append_moves_the_routes_of_the_stored_file_into_the_sorted_segments() {
    // The stored file is a route without a time: it goes after the day with times.
    let joined = append(parsed(NO_ELEVATION), parsed(DAY_ONE));
    assert!(joined.routes.is_empty());
    let segments = segments(&joined);
    assert_eq!(segments.len(), 2);
    assert_eq!(segments[0][0].coordinate.latitude, 50.9005);
    assert_eq!(segments[1][0].coordinate.latitude, 47.5);
}

#[test]
fn an_append_keeps_the_route_points_of_the_added_file() {
    let joined = append(parsed(DAY_ONE), parsed(NO_ELEVATION));
    let segments = segments(&joined);
    assert_eq!(segments.len(), 2);
    assert_eq!(segments[1].len(), 3);
    assert_eq!(segments[1][0].coordinate.latitude, 47.5);
}

#[test]
fn an_append_keeps_the_waypoints_of_both_files_once() {
    let marked = |name: &str| {
        let mut gpx = parsed(DAY_ONE);
        let mut waypoint = Waypoint::new(geo::Point::new(12.0, 51.0));
        waypoint.name = Some(name.to_owned());
        gpx.waypoints.push(waypoint);
        gpx
    };
    let joined = append(marked("Spring"), marked("Spring"));
    assert_eq!(joined.waypoints.len(), 1);
    let joined = append(marked("Spring"), marked("Hut"));
    let names: Vec<_> = joined.waypoints.iter().map(|w| w.name.clone()).collect();
    assert_eq!(names, [Some("Spring".to_owned()), Some("Hut".to_owned())]);
}

#[test]
fn the_spans_give_the_first_and_the_last_time_of_each_line() {
    let first: Timestamp = "2026-05-18T07:00:00Z".parse().unwrap();
    let second: Timestamp = "2026-05-19T06:30:00Z".parse().unwrap();
    let starts: Vec<_> = spans(&parsed(DAYS)).iter().map(|span| span.0).collect();
    assert_eq!(starts, [Some(first), Some(second)]);
    assert!(spans(&parsed(DAYS)).iter().all(|(start, end)| end > start));
    assert_eq!(spans(&parsed(NO_ELEVATION)), [(None, None)]);
}

/// A device writes the first points before it has a fix, without a time. The span and the sort
/// then take the first timed point, so a second import finds the day, and day 1 stays first.
#[test]
fn a_first_point_without_a_time_gives_the_time_of_the_next_point() {
    let mut untimed = parsed(DAY_ONE);
    untimed.tracks[0].segments[0].points[0].time = None;
    let (start, end) = spans(&untimed)[0];
    let second = untimed.tracks[0].segments[0].points[1]
        .time
        .and_then(timestamp);
    assert_eq!(start, second);
    assert_eq!(end, spans(&parsed(DAY_ONE))[0].1);
    let joined = append(parsed(DAY_TWO), untimed);
    let segments = segments(&joined);
    assert_eq!(segments[0][0].coordinate.latitude, 50.9005);
    assert_eq!(segments[1][0].coordinate.latitude, 50.915);
}

#[test]
fn retain_lines_keeps_the_segments_and_routes_that_the_test_accepts() {
    let first: Timestamp = "2026-05-18T07:00:00Z".parse().unwrap();
    let kept = retain_lines(parsed(DAYS), |(start, _)| start != Some(first));
    let segments = segments(&kept);
    assert_eq!(segments.len(), 1);
    assert_eq!(segments[0][0].coordinate.latitude, 50.915);
    let route = retain_lines(parsed(NO_ELEVATION), |(start, _)| start.is_none());
    assert_eq!(spans(&route), [(None, None)]);
    let none = retain_lines(parsed(NO_ELEVATION), |_| false);
    assert!(spans(&none).is_empty());
}

#[test]
fn an_elevation_that_is_no_number_counts_as_missing() {
    let text = PLANNED
        .replace("<ele>320.0</ele>", "<ele>NaN</ele>")
        .replace("<ele>310.0</ele>", "<ele>inf</ele>");
    let segments = segments(&parsed(&text));
    let elevations: Vec<_> = segments[0].iter().map(|point| point.elevation).collect();
    assert_eq!(
        elevations,
        [Some(300.0), None, None, Some(350.0), Some(340.0)]
    );
    let mut gpx = parsed(&text);
    assert_eq!(missing_elevations(&gpx).len(), 2);
    fill_elevations(&mut gpx, &[Some(320.0), Some(310.0)]);
    assert!(missing_elevations(&gpx).is_empty());
}

#[test]
fn the_outdooractive_link_comes_from_the_metadata() {
    assert_eq!(
        outdooractive_link(&parsed(NO_ELEVATION)).as_deref(),
        Some("https://www.outdooractive.com/r/123456789")
    );
    assert_eq!(outdooractive_link(&parsed(PLANNED)), None);
}

#[test]
fn only_a_web_page_of_outdooractive_counts_as_its_link() {
    for (href, expected) in [
        ("https://www.outdooractive.com/r/1", true),
        ("http://outdooractive.com/r/1", true),
        (" https://www.outdooractive.com/r/1 ", true),
        ("https://www.outdooractive.com.example.org/r/1", false),
        ("https://example.org/outdooractive.com", false),
        ("javascript:alert(1)//outdooractive.com", false),
        ("file:///outdooractive.com", false),
        ("not a url", false),
    ] {
        assert_eq!(outdooractive_url(href).is_some(), expected, "{href}");
    }
}

#[test]
fn the_missing_elevations_of_a_track_segment_fill_too() {
    let text = r#"<?xml version="1.0" encoding="UTF-8"?>
<gpx version="1.1" creator="test" xmlns="http://www.topografix.com/GPX/1/1">
<trk><name>Invented</name><trkseg>
<trkpt lat="47.5" lon="9.5"></trkpt>
<trkpt lat="47.6" lon="9.6"><ele>500</ele></trkpt>
<trkpt lat="47.7" lon="9.7"></trkpt>
</trkseg></trk></gpx>"#;
    let mut gpx = parsed(text);
    assert_eq!(missing_elevations(&gpx).len(), 2);
    fill_elevations(&mut gpx, &[Some(400.0), Some(600.0)]);
    let elevations: Vec<_> = segments(&gpx)[0]
        .iter()
        .map(|point| point.elevation)
        .collect();
    assert_eq!(elevations, [Some(400.0), Some(500.0), Some(600.0)]);
}
