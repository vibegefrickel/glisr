//! The filters of the requests to the WFS along the track, pure. Each filter is an `Intersects`
//! of FES 2.0 with a `gml:MultiCurve` of the simplified lines of the track near Germany, so the
//! BfN gives only the areas that the lines meet, and not every area in the box of a long track.
//!
//! The WFS takes the filter only in a GET request: a POST answers with a redirect to the
//! capabilities. `DWithin` and `fes:Or` answer 400, so the filter cannot widen the lines. The
//! positions are in the order latitude, longitude, and each geometry needs a `gml:id` (checked on
//! 2026-11-27).

use std::mem::take;

use super::{GERMANY, WGS84};
use crate::{areas::corridor, model::Coordinate};

/// The most bytes of one URL of the WFS. The BfN answered a URL of 7244 bytes, refused one of
/// 7904 bytes with 400 and one of 9444 bytes with 414 (measured 2026-11-27).
pub(super) const URL_LIMIT: usize = 7000;

/// The tolerance of the simplification in metres, a bound on the distance (`corridor::within`).
/// A planned track has a point every few metres, and a URL takes about 300 points, so the full
/// track needs many requests. The sections come from the full track, so the tolerance only
/// decides which areas the BfN gives: an area that the track enters by less than about the
/// tolerance can be missing.
const TOLERANCE_M: f64 = 50.0;

/// The start of a filter, up to the first line.
const HEAD: &str = "<fes:Filter xmlns:fes=\"http://www.opengis.net/fes/2.0\" \
    xmlns:gml=\"http://www.opengis.net/gml/3.2\"><fes:Intersects>\
    <fes:ValueReference>shape</fes:ValueReference>\
    <gml:MultiCurve gml:id=\"track\" srsName=\"urn:ogc:def:crs:EPSG::4326\">";

/// The end of a filter, after the last line.
const TAIL: &str = "</gml:MultiCurve></fes:Intersects></fes:Filter>";

/// The end of a line.
const LINE_TAIL: &str = "</gml:posList></gml:LineString></gml:curveMember>";

/// The start of the line `index` of a filter, up to its first position.
fn line_head(index: usize) -> String {
    format!(
        "<gml:curveMember><gml:LineString gml:id=\"l{index}\" srsName=\"{WGS84}\"><gml:posList>"
    )
}

/// `true` when `point` lies in the box of Germany with its margin.
fn near_germany(point: Coordinate) -> bool {
    let (south_west, north_east) = GERMANY;
    (south_west.latitude..=north_east.latitude).contains(&point.latitude)
        && (south_west.longitude..=north_east.longitude).contains(&point.longitude)
}

/// The filters of the parts of `lines` near Germany, simplified, each filter at most `room`
/// bytes after the URL encoding. No part near Germany gives no filter.
pub(super) fn filters(lines: &[Vec<Coordinate>], room: usize) -> Vec<String> {
    let mut pack = Pack::new(room);
    for part in corridor::parts(lines, near_germany) {
        let line = corridor::within(&part, TOLERANCE_M);
        if line.len() < 2 {
            continue;
        }
        for point in line {
            pack.push(point);
        }
        pack.end_line();
    }
    pack.finish().iter().map(|lines| filter(lines)).collect()
}

/// The text of one filter with `lines`.
fn filter(lines: &[Vec<Coordinate>]) -> String {
    let members: Vec<String> = lines
        .iter()
        .enumerate()
        .map(|(index, line)| {
            format!(
                "{}{}{LINE_TAIL}",
                line_head(index),
                corridor::positions(line, " ", " ")
            )
        })
        .collect();
    let members = members.concat();
    format!("{HEAD}{members}{TAIL}")
}

/// The encoded bytes of the position of `point` in a `gml:posList`.
fn point_cost(point: Coordinate) -> usize {
    corridor::encoded_len(&corridor::positions(&[point], " ", " "))
}

/// The encoded bytes of the start and the end of the line `index`.
fn line_cost(index: usize) -> usize {
    corridor::encoded_len(&line_head(index)) + corridor::encoded_len(LINE_TAIL)
}

/// The encoded bytes of the start and the end of a filter.
fn frame_cost() -> usize {
    corridor::encoded_len(HEAD) + corridor::encoded_len(TAIL)
}

/// The lines of the requests, filled one point at a time until a request has no room left.
struct Pack {
    room: usize,
    /// The lines of each full request.
    requests: Vec<Vec<Vec<Coordinate>>>,
    /// The whole lines of the request that fills now.
    lines: Vec<Vec<Coordinate>>,
    /// The line that fills now.
    piece: Vec<Coordinate>,
    /// The encoded bytes of the request that fills now.
    used: usize,
}

impl Pack {
    fn new(room: usize) -> Self {
        Self {
            room,
            requests: Vec::new(),
            lines: Vec::new(),
            piece: Vec::new(),
            used: frame_cost(),
        }
    }

    /// The encoded bytes that `point` adds to the line that fills now.
    fn cost(&self, point: Coordinate) -> usize {
        if self.piece.is_empty() {
            line_cost(self.lines.len()) + point_cost(point)
        } else {
            1 + point_cost(point)
        }
    }

    /// Adds `point` to the line. Without room, the request closes first. A request takes at
    /// least one line of two points, so a small room cannot stop the pack.
    fn push(&mut self, point: Coordinate) {
        loop {
            let cost = self.cost(point);
            let alone = self.lines.is_empty() && self.piece.len() < 2;
            if self.used + cost <= self.room || alone {
                self.piece.push(point);
                self.used += cost;
                return;
            }
            self.next_request();
        }
    }

    /// Closes the request. A line of two points or more goes with it, and its last point starts
    /// the line of the next request, so the track has no gap between two requests.
    fn next_request(&mut self) {
        let carry = if self.piece.len() >= 2 {
            let last = self.piece.last().copied();
            self.lines.push(take(&mut self.piece));
            last.into_iter().collect()
        } else {
            take(&mut self.piece)
        };
        self.requests.push(take(&mut self.lines));
        self.used = frame_cost();
        for point in carry {
            self.used += self.cost(point);
            self.piece.push(point);
        }
    }

    /// Ends the line that fills now.
    fn end_line(&mut self) {
        let piece = take(&mut self.piece);
        if piece.len() >= 2 {
            self.lines.push(piece);
        }
    }

    /// The lines of each request.
    fn finish(mut self) -> Vec<Vec<Vec<Coordinate>>> {
        self.end_line();
        if !self.lines.is_empty() {
            self.requests.push(self.lines);
        }
        self.requests
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(latitude: f64, longitude: f64) -> Coordinate {
        Coordinate {
            latitude,
            longitude,
        }
    }

    /// A zigzag of `points` points to the east from Leipzig, 0.1° apart, with a swing of 0.05°,
    /// so the simplification keeps each point.
    fn zigzag(points: u32) -> Vec<Coordinate> {
        (0..points)
            .map(|index| {
                let north = if index % 2 == 0 { 0.0 } else { 0.05 };
                at(51.0 + north, 12.0 + f64::from(index) / 10.0)
            })
            .collect()
    }

    /// The positions of each line of `filter`.
    fn lines_of(filter: &str) -> Vec<String> {
        filter
            .split("<gml:posList>")
            .skip(1)
            .filter_map(|rest| rest.split("</gml:posList>").next())
            .map(str::to_owned)
            .collect()
    }

    #[test]
    fn a_short_line_gives_one_multi_curve_with_the_positions_in_latitude_longitude() {
        let filters = filters(&[vec![at(51.355, 12.27), at(51.37, 12.30)]], URL_LIMIT);
        assert_eq!(
            filters,
            ["<fes:Filter xmlns:fes=\"http://www.opengis.net/fes/2.0\" \
              xmlns:gml=\"http://www.opengis.net/gml/3.2\"><fes:Intersects>\
              <fes:ValueReference>shape</fes:ValueReference>\
              <gml:MultiCurve gml:id=\"track\" srsName=\"urn:ogc:def:crs:EPSG::4326\">\
              <gml:curveMember><gml:LineString gml:id=\"l0\" srsName=\"urn:ogc:def:crs:EPSG::4326\">\
              <gml:posList>51.35500 12.27000 51.37000 12.30000</gml:posList></gml:LineString>\
              </gml:curveMember></gml:MultiCurve></fes:Intersects></fes:Filter>"]
        );
    }

    #[test]
    fn a_line_without_room_goes_on_in_the_next_request_from_its_last_point() {
        let line = zigzag(5);
        let three = point_cost(line[0]) * 3 + 2;
        let room = frame_cost() + line_cost(0) + three;
        let filters = filters(std::slice::from_ref(&line), room);
        assert_eq!(filters.len(), 2);
        assert_eq!(
            lines_of(&filters[0]),
            [corridor::positions(&line[..3], " ", " ")]
        );
        assert_eq!(
            lines_of(&filters[1]),
            [corridor::positions(&line[2..], " ", " ")]
        );
        assert!(
            filters
                .iter()
                .all(|filter| corridor::encoded_len(filter) <= room)
        );
    }

    #[test]
    fn two_lines_share_a_request_and_a_tiny_room_still_gives_lines_of_two_points() {
        let morning = zigzag(3);
        let evening: Vec<Coordinate> = zigzag(3)
            .into_iter()
            .map(|point| at(point.latitude + 1.0, point.longitude))
            .collect();
        let filters = filters(&[morning.clone(), evening.clone()], URL_LIMIT);
        assert_eq!(filters.len(), 1);
        assert!(filters[0].contains("gml:id=\"l1\""), "{}", filters[0]);
        assert_eq!(
            lines_of(&filters[0]),
            [
                corridor::positions(&morning, " ", " "),
                corridor::positions(&evening, " ", " ")
            ]
        );
        let tiny = super::filters(&[zigzag(4)], 0);
        let pairs: Vec<usize> = tiny
            .iter()
            .map(|filter| lines_of(filter)[0].split(' ').count())
            .collect();
        assert_eq!(pairs, [4, 4, 4]);
    }

    #[test]
    fn the_tip_of_an_out_and_back_spur_stays() {
        // To the east, then 2 km north to a summit and back on the same points, then on to the
        // east. Each turn has a triangle of the area 0.
        let mut line: Vec<Coordinate> = (0..=10)
            .map(|step| at(51.0, 12.0 + f64::from(step) / 1000.0))
            .collect();
        let spur: Vec<Coordinate> = (1..=20)
            .map(|step| at(51.0 + f64::from(step) / 1000.0, 12.01))
            .collect();
        line.extend(spur.iter().copied());
        line.extend(spur.iter().rev().skip(1).copied());
        line.extend((10..=20).map(|step| at(51.0, 12.0 + f64::from(step) / 1000.0)));
        let filters = filters(&[line], URL_LIMIT);
        let tip = corridor::positions(&[at(51.02, 12.01)], " ", " ");
        assert_eq!(filters.len(), 1);
        assert!(filters[0].contains(&tip), "{}", filters[0]);
    }

    #[test]
    fn only_the_parts_near_germany_ask_and_a_lone_point_drops() {
        // From Lisbon to Leipzig and back to Madrid: only Leipzig with its neighbours asks.
        let lisbon = at(38.7, -9.2);
        let leipzig = at(51.34, 12.37);
        let madrid = at(40.4, -3.7);
        let filters = filters(&[vec![lisbon, leipzig, madrid]], URL_LIMIT);
        assert_eq!(
            filters
                .iter()
                .map(|filter| lines_of(filter))
                .collect::<Vec<_>>(),
            [[corridor::positions(&[lisbon, leipzig, madrid], " ", " ")]]
        );
        assert!(super::filters(&[vec![lisbon, madrid]], URL_LIMIT).is_empty());
        assert!(super::filters(&[vec![leipzig]], URL_LIMIT).is_empty());
    }

    #[test]
    fn a_request_that_closes_on_a_lone_point_carries_the_point_to_the_next_one() {
        let (a, b, c, d) = (
            at(51.0, 12.0),
            at(51.0, 12.1),
            at(51.1, 12.0),
            at(51.1, 12.1),
        );
        let mut pack = Pack::new(usize::MAX);
        pack.push(a);
        pack.push(b);
        pack.end_line();
        pack.push(c);
        // The room holds the second line up to its first point, and not one point more.
        pack.room = pack.used;
        pack.push(d);
        assert_eq!(pack.requests, [vec![vec![a, b]]]);
        assert_eq!(pack.piece, [c, d]);
    }
}
