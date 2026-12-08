//! The read of a `.poly` file of Geofabrik, the polygon format of Osmosis, pure. The file gives the
//! coverage of its extract.

use anyhow::{Context, bail};
use geo::{Contains, Point, Polygon};

use super::shape::{Rings, line};

/// The rings of a `.poly` text. A section whose name starts with `!` is a hole. It belongs to the
/// first outline that holds its first position.
pub(crate) fn read(text: &str) -> anyhow::Result<Rings> {
    let mut lines = text.lines().map(str::trim).filter(|line| !line.is_empty());
    lines.next().context("the polygon file is empty")?;
    let mut outlines: Vec<Vec<[f64; 2]>> = Vec::new();
    let mut holes = Vec::new();
    loop {
        let name = lines.next().context("the polygon file has no last END")?;
        if name == "END" {
            break;
        }
        let ring = ring(&mut lines).with_context(|| format!("read the section {name}"))?;
        if name.starts_with('!') {
            holes.push(ring);
        } else {
            outlines.push(ring);
        }
    }
    let mut polygons: Rings = outlines.into_iter().map(|outline| vec![outline]).collect();
    for hole in holes {
        let Some(&[longitude, latitude]) = hole.first() else {
            continue;
        };
        let holder = polygons.iter_mut().find(|polygon| {
            Polygon::new(line(&polygon[0]), Vec::new()).contains(&Point::new(longitude, latitude))
        });
        if let Some(polygon) = holder {
            polygon.push(hole);
        }
    }
    Ok(polygons)
}

/// The positions of one section up to its `END`.
fn ring<'a>(lines: &mut impl Iterator<Item = &'a str>) -> anyhow::Result<Vec<[f64; 2]>> {
    let mut ring = Vec::new();
    for line in lines {
        if line == "END" {
            if ring.len() < 3 {
                bail!("a ring has fewer than 3 positions");
            }
            return Ok(ring);
        }
        let mut numbers = line.split_whitespace().map(str::parse::<f64>);
        let (Some(Ok(longitude)), Some(Ok(latitude)), None) =
            (numbers.next(), numbers.next(), numbers.next())
        else {
            bail!("the line \"{line}\" is no position");
        };
        ring.push([longitude, latitude]);
    }
    bail!("the section has no END")
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXAMPLE: &str = include_str!("fixtures/example.poly");

    #[test]
    fn a_polygon_file_gives_its_outlines_with_their_holes() {
        let rings = read(EXAMPLE).unwrap();
        assert_eq!(rings.len(), 2);
        assert_eq!(rings[0].len(), 2, "the first outline holds the hole");
        assert_eq!(rings[1].len(), 1);
        assert_eq!(rings[0][0][0], [10.0, 50.0]);
        assert_eq!(rings[0][1][0], [10.5, 50.5]);
        assert_eq!(rings[1][0][1], [21.0, 48.0]);
    }

    #[test]
    fn a_hole_outside_every_outline_is_dropped() {
        let text = "x\n1\n0 0\n1 0\n1 1\nEND\n!2\n5 5\n6 5\n6 6\nEND\nEND\n";
        assert_eq!(
            read(text).unwrap(),
            vec![vec![vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]]]]
        );
    }

    #[test]
    fn a_broken_polygon_file_is_an_error() {
        for (text, error) in [
            ("", "the polygon file is empty"),
            (
                "x\n1\n0 0\n1 0\n1 1\nEND\n",
                "the polygon file has no last END",
            ),
            ("x\n1\n0 0\n1 0\n", "the section has no END"),
            (
                "x\n1\n0 0\n1 0\nEND\nEND\n",
                "a ring has fewer than 3 positions",
            ),
            (
                "x\n1\n0 north\nEND\nEND\n",
                "the line \"0 north\" is no position",
            ),
            (
                "x\n1\n0 1 2\nEND\nEND\n",
                "the line \"0 1 2\" is no position",
            ),
        ] {
            let text = format!("{:#}", read(text).unwrap_err());
            assert!(text.contains(error), "{text}");
        }
    }
}
