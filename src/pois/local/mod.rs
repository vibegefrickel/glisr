//! The POIs of the offline file along a track: the parts inside the coverage, the boxes around
//! them and the parts outside, which only a web service can answer. Pure over an open file.

use geo::{Coord, Rect};

use crate::{
    areas::corridor,
    model::{Coordinate, Poi, PoiCategory},
    offline::{read::Offline, shape},
};

/// The edge in degrees at which a box of the track closes. A box over a whole diagonal track
/// holds most of a region, and the R*Tree reads many boxes at a low cost.
const EDGE_DEGREES: f64 = 0.1;

/// The POIs of the offline file near the track, not yet placed, and the parts of the track
/// outside the coverage.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Local {
    pub(crate) found: Vec<Poi>,
    pub(crate) outside: Vec<Vec<Coordinate>>,
}

/// The POIs of `categories` in the boxes of the parts of `lines` inside the coverage, and the
/// parts outside. `along::place` later drops the POIs beyond the corridor.
pub(crate) fn read(
    offline: &Offline,
    lines: &[Vec<Coordinate>],
    categories: &[PoiCategory],
    corridor_m: u32,
) -> anyhow::Result<Local> {
    // A point near the border reads the offline file and asks the web too, so a failed web part
    // keeps the offline POIs. `along::place` drops the POIs that both give.
    let inside = corridor::parts(lines, |point| offline.covers(point));
    let outside = corridor::parts(lines, |point| !covered(offline, point, corridor_m));
    let found = offline
        .pois(&boxes(&inside, corridor_m))?
        .into_iter()
        .filter(|poi| categories.contains(&poi.category))
        .collect();
    Ok(Local { found, outside })
}

/// Whether the coverage holds the 4 corners of the corridor box around `point`, so no POI of
/// the corridor near the border of the coverage goes missing.
fn covered(offline: &Offline, point: Coordinate, corridor_m: u32) -> bool {
    let rect = pad((point, point), corridor_m);
    let (low, high) = (rect.min(), rect.max());
    [
        (low.y, low.x),
        (low.y, high.x),
        (high.y, low.x),
        (high.y, high.x),
    ]
    .into_iter()
    .all(|(latitude, longitude)| {
        offline.covers(Coordinate {
            latitude,
            longitude,
        })
    })
}

/// The boxes of `parts` with the corridor around each. A box closes when it grows past
/// `EDGE_DEGREES`, and the next one starts at the last point, so no step falls between boxes.
/// shortcut: a part across the antimeridian gives a box over the whole world, so the offline
/// regions need a split there.
pub(crate) fn boxes(parts: &[Vec<Coordinate>], corridor_m: u32) -> Vec<Rect<f64>> {
    let mut boxes = Vec::new();
    for part in parts {
        let Some(&first) = part.first() else {
            continue;
        };
        let (mut current, mut previous) = ((first, first), first);
        for &point in &part[1..] {
            let grown = grow(current, point);
            if grown.1.latitude - grown.0.latitude > EDGE_DEGREES
                || grown.1.longitude - grown.0.longitude > EDGE_DEGREES
            {
                boxes.push(pad(current, corridor_m));
                current = grow((previous, previous), point);
            } else {
                current = grown;
            }
            previous = point;
        }
        boxes.push(pad(current, corridor_m));
    }
    boxes
}

/// The corners (south-west, north-east) of the box that also holds `point`.
const fn grow(
    (low, high): (Coordinate, Coordinate),
    point: Coordinate,
) -> (Coordinate, Coordinate) {
    (
        Coordinate {
            latitude: low.latitude.min(point.latitude),
            longitude: low.longitude.min(point.longitude),
        },
        Coordinate {
            latitude: high.latitude.max(point.latitude),
            longitude: high.longitude.max(point.longitude),
        },
    )
}

/// The box of the corners with `corridor_m` on each side. The margins are those of
/// `shape::around` at the latitude that is farthest from the equator, where a degree is
/// shortest, so near a pole the box takes every longitude.
fn pad((low, high): (Coordinate, Coordinate), corridor_m: u32) -> Rect<f64> {
    let farthest = Coordinate {
        latitude: low.latitude.abs().max(high.latitude.abs()),
        longitude: 0.0,
    };
    let margin = shape::around(farthest, f64::from(corridor_m));
    let (latitude, longitude) = (margin.max().y - farthest.latitude, margin.max().x);
    Rect::new(
        Coord {
            x: low.longitude - longitude,
            y: low.latitude - latitude,
        },
        Coord {
            x: high.longitude + longitude,
            y: high.latitude + latitude,
        },
    )
}

#[cfg(test)]
mod tests;
