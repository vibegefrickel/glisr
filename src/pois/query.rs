//! The Overpass query of the POIs along a track, pure.
//!
//! Each tag statement carries its own `around` filter with the line of the track, so Overpass
//! looks only into the corridor, also for a long diagonal track with a large box. The line is
//! the track simplified with Visvalingam–Whyatt (`geo`), so the query stays below
//! `QUERY_LIMIT`, although the line repeats in each statement. The radius of `around` is the corridor plus the largest distance of a point of
//! the track from the simplified line. The exact distance from the full track follows in
//! `along`, which drops a POI outside the corridor. Douglas–Peucker of `geo` recurses once per
//! kept point and overflows the stack of a task on a long track, so glisr does not use it.

use geo::{LineString, SimplifyVwIdx};

use super::categories;
use crate::model::{Coordinate, PoiCategory};

/// The most bytes of the URL-encoded query. glisr sends the query as the parameter `data` of a
/// GET request. Apache and nginx refuse a request line of more than 8 KiB by default, so the
/// limit leaves 1 KiB for the method, the host and the path.
pub(crate) const QUERY_LIMIT: usize = 7000;

/// The metres per degree of latitude on the sphere of `geo::Haversine`.
const METRES_PER_DEGREE: f64 = 111_195.08;

/// The first tolerance of the simplification in metres. Each step multiplies it by √2, so the
/// query uses most of `QUERY_LIMIT`. Visvalingam–Whyatt takes its square, an area.
const FIRST_TOLERANCE: f64 = 10.0;

/// The steps of the simplification. The last tolerance is about 5000 km, which leaves the two
/// ends of the line.
const STEPS: u32 = 40;

/// The margin of the radius in metres for the rounding of the coordinates to 5 decimals.
const ROUNDING_M: f64 = 5.0;

/// A query of the POIs and the radius of its `around`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Query {
    pub(crate) text: String,
    pub(crate) radius_m: u32,
}

/// The query of the POIs of `categories` within `corridor_m` of the track `lines`, or `None`
/// without a point or without a category.
pub(crate) fn build(
    lines: &[Vec<Coordinate>],
    categories: &[PoiCategory],
    corridor_m: u32,
) -> Option<Query> {
    let filters = categories::filters(categories);
    let points: Vec<Coordinate> = lines.iter().flatten().copied().collect();
    if points.is_empty() || filters.is_empty() {
        return None;
    }
    let mut tolerance = FIRST_TOLERANCE;
    let mut query = None;
    for _ in 0..STEPS {
        let (line, deviation) = simplified(&points, tolerance);
        // The plane of `simplified` stretches a distance by a few percent at most.
        let radius = f64::from(corridor_m) + deviation * 1.05 + ROUNDING_M;
        let radius_m =
            u32::try_from(tuilibr::cells::trunc_to_i64(radius.ceil())).unwrap_or(u32::MAX);
        let text = text(&line, radius_m, &filters);
        let fits = encoded_len(&text) <= QUERY_LIMIT;
        query = Some(Query { text, radius_m });
        if fits {
            break;
        }
        tolerance *= std::f64::consts::SQRT_2;
    }
    query
}

/// The points of the line that Visvalingam–Whyatt keeps with the tolerance `tolerance_m`, and
/// the largest distance in metres of a point of the line from the kept line. The points go into
/// a plane in metres around the mean latitude first.
fn simplified(points: &[Coordinate], tolerance_m: f64) -> (Vec<Coordinate>, f64) {
    let count = f64::from(u32::try_from(points.len()).unwrap_or(u32::MAX));
    let mean = points.iter().map(|point| point.latitude).sum::<f64>() / count;
    let scale = mean.to_radians().cos() * METRES_PER_DEGREE;
    let flat: Vec<(f64, f64)> = points
        .iter()
        .map(|point| (point.longitude * scale, point.latitude * METRES_PER_DEGREE))
        .collect();
    let kept = LineString::from(flat.clone()).simplify_vw_idx(tolerance_m * tolerance_m);
    let deviation = kept
        .windows(2)
        .filter_map(|pair| {
            let (&from, &to) = (pair.first()?, pair.last()?);
            let (start, end) = (*flat.get(from)?, *flat.get(to)?);
            flat.get(from + 1..to).map(|inside| {
                inside
                    .iter()
                    .map(|&point| off_segment(point, start, end))
                    .fold(0.0, f64::max)
            })
        })
        .fold(0.0, f64::max);
    let line = kept
        .into_iter()
        .filter_map(|index| points.get(index).copied())
        .collect();
    (line, deviation)
}

/// The distance of `point` from the segment from `from` to `to`, in the plane.
fn off_segment(point: (f64, f64), from: (f64, f64), to: (f64, f64)) -> f64 {
    let (step_x, step_y) = (to.0 - from.0, to.1 - from.1);
    let (rest_x, rest_y) = (point.0 - from.0, point.1 - from.1);
    let length = step_x.mul_add(step_x, step_y * step_y);
    let share = if length > 0.0 {
        (rest_x.mul_add(step_x, rest_y * step_y) / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    share
        .mul_add(-step_x, rest_x)
        .hypot(share.mul_add(-step_y, rest_y))
}

/// The text of the query: one tag statement per key, each with `around` along `line`. A way or
/// a relation gives its centre.
fn text(line: &[Coordinate], radius_m: u32, filters: &[(&str, Vec<&str>)]) -> String {
    let coordinates: Vec<String> = line
        .iter()
        .map(|point| format!("{:.5},{:.5}", point.latitude, point.longitude))
        .collect();
    let around = format!("(around:{radius_m},{})", coordinates.join(","));
    let statements: String = filters
        .iter()
        .map(|(key, values)| match values.as_slice() {
            [value] => format!("nwr[\"{key}\"=\"{value}\"]{around};"),
            _ => format!("nwr[\"{key}\"~\"^({})$\"]{around};", values.join("|")),
        })
        .collect();
    format!("[out:json][timeout:60];({statements});out center;")
}

/// The length of `text` as a form-encoded parameter value: a letter, a digit and `*-._` stay, a
/// space becomes `+`, and every other byte takes 3 bytes.
fn encoded_len(text: &str) -> usize {
    text.bytes()
        .map(|byte| {
            if byte.is_ascii_alphanumeric() || b"*-._ ".contains(&byte) {
                1
            } else {
                3
            }
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http;

    fn at(latitude: f64, longitude: f64) -> Coordinate {
        Coordinate {
            latitude,
            longitude,
        }
    }

    /// A zigzag of `points` points to the east, 0.001° apart, with a step of `swing`° north and
    /// back.
    fn zigzag(points: u32, swing: f64) -> Vec<Coordinate> {
        (0..points)
            .map(|index| {
                let north = if index % 2 == 0 { 0.0 } else { swing };
                at(50.9 + north, 10.0 + f64::from(index) * 0.001)
            })
            .collect()
    }

    #[test]
    fn a_short_track_keeps_its_points_and_the_corridor() {
        let line = vec![at(50.9, 10.3), at(50.91, 10.31), at(50.9, 10.32)];
        let query = build(&[line], &[PoiCategory::Bakery], 1000).unwrap();
        assert_eq!(query.radius_m, 1005);
        assert_eq!(
            query.text,
            "[out:json][timeout:60];\
             (nwr[\"shop\"=\"bakery\"](around:1005,50.90000,10.30000,50.91000,10.31000,50.90000,10.32000);\
             );out center;"
        );
        let two = build(
            &[vec![at(50.9, 10.3)]],
            &[PoiCategory::Bakery, PoiCategory::TrainStation],
            1000,
        )
        .unwrap();
        assert_eq!(
            two.text,
            "[out:json][timeout:60];\
             (nwr[\"shop\"=\"bakery\"](around:1005,50.90000,10.30000);\
             nwr[\"railway\"~\"^(station|halt)$\"](around:1005,50.90000,10.30000););out center;"
        );
    }

    #[test]
    fn a_straight_line_loses_its_middle_points() {
        let line: Vec<Coordinate> = (0..50)
            .map(|index| at(50.9, 10.0 + f64::from(index) * 0.01))
            .collect();
        let (kept, deviation) = simplified(&line, 10.0);
        assert_eq!(kept, [line[0], line[49]]);
        assert!(deviation < 0.01, "{deviation}");
    }

    #[test]
    fn a_long_track_simplifies_until_the_query_fits_and_the_radius_grows() {
        let lines = vec![zigzag(3000, 0.002), zigzag(1000, 0.001)];
        let query = build(&lines, &PoiCategory::ALL, 1000).unwrap();
        let encoded = http::url("http://x", "", &[("data", &query.text)]).unwrap();
        let value = encoded.query().unwrap().trim_start_matches("data=");
        assert_eq!(encoded_len(&query.text), value.len());
        assert!(value.len() <= QUERY_LIMIT, "{}", value.len());
        // The zigzag swings 222 m, so the simplified line leaves a point up to 222 m off.
        assert!(query.radius_m > 1200, "{}", query.radius_m);
        assert!(query.radius_m < 1300, "{}", query.radius_m);
        assert!(
            query
                .text
                .starts_with("[out:json][timeout:60];(nwr[\"shop\"~")
        );
        assert!(
            query
                .text
                .contains("nwr[\"railway\"~\"^(station|halt)$\"](around:")
        );
        // Six keys, so the line is in the query six times.
        assert_eq!(query.text.matches("(around:").count(), 6);
        assert!(query.text.ends_with(";);out center;"));
    }

    #[test]
    fn no_point_or_no_category_gives_no_query() {
        assert_eq!(build(&[Vec::new()], &PoiCategory::ALL, 1000), None);
        assert_eq!(build(&[vec![at(50.9, 10.3)]], &[], 1000), None);
        let lone = build(&[vec![at(50.9, 10.3)]], &[PoiCategory::Shelter], 500).unwrap();
        assert!(
            lone.text.contains("(around:505,50.90000,10.30000);"),
            "{}",
            lone.text
        );
    }

    #[test]
    fn the_encoded_length_counts_three_bytes_for_a_special_byte() {
        assert_eq!(encoded_len("ab.-_* "), 7);
        assert_eq!(encoded_len("a,b"), 5);
        assert_eq!(encoded_len("ü"), 6);
    }
}
