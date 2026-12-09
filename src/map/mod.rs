//! The tile map of the Routes tab: the tile math (`tiles`), the servers and their attribution
//! (`layer`), the tile cache with its cap (`cache`), the fetch through the cache (`fetch`) and
//! the picture with the tracks and the protected areas (`render`).

pub(crate) mod cache;
pub(crate) mod fetch;
pub(crate) mod layer;
pub(crate) mod render;
pub(crate) mod tiles;

use tuilibr::pictures::shape::copies::Bitmap;

use crate::model::{AdventureId, Coordinate, MapLayer, PoiGroup, TrackKind};
use tiles::MapFrame;

/// One track in the picture, in the order of the draw.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Stroke {
    pub(crate) kind: TrackKind,
    pub(crate) bright: bool,
    /// The track on top gets the marks of its start and its end.
    pub(crate) marked: bool,
}

/// A POI on the map in the colour of its group. The POI in the centre after Enter gets a larger
/// dot.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Pin {
    pub(crate) at: Coordinate,
    pub(crate) focused: bool,
    pub(crate) group: PoiGroup,
}

/// What a map picture shows. Two equal specs give the same picture, so the picture of a spec
/// renders one time.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct MapSpec {
    pub(crate) adventure: AdventureId,
    pub(crate) layer: MapLayer,
    pub(crate) frame: MapFrame,
    /// The tracks in the order of the draw, the track on top last.
    pub(crate) strokes: Vec<Stroke>,
    /// `za` over a box in Germany: the overlay of the BfN.
    pub(crate) overlay: bool,
    /// `zt`: the marked routes of Waymarked Trails for the activity of the adventure, else
    /// empty.
    pub(crate) routes: &'static [layer::Routes],
    /// The POIs along the track on top.
    pub(crate) pins: Vec<Pin>,
    /// The marker of the profile: a red dot with a dark ring at its point.
    pub(crate) marker: Option<Coordinate>,
}

/// The picture of a spec, and the number of its tiles that did not load. A missing tile leaves
/// a plain gap.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MapPicture {
    pub(crate) bitmap: Bitmap,
    pub(crate) missing: usize,
    /// The error of the overlay of the BfN, when it did not load. The picture has no overlay.
    pub(crate) overlay_error: Option<String>,
}

/// A cell of this many pixels down or more belongs to a dense screen.
const DENSE_CELL: u16 = 28;

/// The pixels of the picture for a box of `columns` × `rows` cells of `cell` pixels. On a dense
/// screen, the picture takes half the pixels and the terminal scales it up, so the labels of
/// the tiles keep a size that the eye can read.
pub(crate) fn picture_size((columns, rows): (u16, u16), (width, height): (u16, u16)) -> (u32, u32) {
    let density = if height >= DENSE_CELL { 2 } else { 1 };
    (
        u32::from(columns) * u32::from(width) / density,
        u32::from(rows) * u32::from(height) / density,
    )
}

/// The cells of the margin on each side of a box of `columns` × `rows` cells of `cell` pixels.
/// A drag inside the margin moves only the crop of the picture. The margin is the same on
/// each side in pixels and at most doubles the pixels of the picture. `capped_margin` makes it
/// smaller for the tiles (the tile usage policy of the OSMF allows no prefetch).
pub(crate) fn margin_cells((columns, rows): (u16, u16), (width, height): (u16, u16)) -> (u16, u16) {
    let across = f64::from(columns) * f64::from(width);
    let down = f64::from(rows) * f64::from(height);
    // (across + 2m) × (down + 2m) = 2 × across × down
    let sum = across + down;
    let margin = (sum.mul_add(sum, 4.0 * across * down).sqrt() - sum) / 4.0;
    let cells = |size: u16| {
        tuilibr::cells::clamp_to_u16(tuilibr::cells::trunc_to_i64(
            margin / f64::from(size.max(1)),
        ))
    };
    (cells(width), cells(height))
}

/// The margin of `margin_cells` around the box frame `boxed` of `cells`, made smaller until the
/// picture asks for at most twice the tiles of the box alone. An axis whose tiles double with
/// one cell of margin gets no margin. Then the axis with more pixels of margin gives up one cell
/// at a time.
pub(crate) fn capped_margin(boxed: &MapFrame, cells: (u16, u16), cell: (u16, u16)) -> (u16, u16) {
    let most = 2 * boxed.tiles().len();
    let tiles = |(x, y): (u16, u16)| {
        let size = picture_size((cells.0 + 2 * x, cells.1 + 2 * y), cell);
        MapFrame::around(boxed.centre_share(), boxed.zoom, boxed.scale, size)
            .tiles()
            .len()
    };
    let (mut x, mut y) = margin_cells(cells, cell);
    if x > 0 && tiles((1, 0)) >= most {
        x = 0;
    }
    if y > 0 && tiles((0, 1)) >= most {
        y = 0;
    }
    while (x, y) != (0, 0) && tiles((x, y)) > most {
        if x > 0 && u32::from(x) * u32::from(cell.0) >= u32::from(y) * u32::from(cell.1) {
            x -= 1;
        } else {
            y -= 1;
        }
    }
    (x, y)
}

impl MapSpec {
    /// `true` when `other` differs only in its frame or in its marker, so the picture of this
    /// spec can show the place of `other` with a crop until the picture of `other` comes. A move
    /// of the marker keeps the old picture until the new one comes.
    pub(crate) fn same_scene(&self, other: &Self) -> bool {
        Self {
            frame: other.frame,
            marker: other.marker,
            ..self.clone()
        } == *other
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_margin_at_most_doubles_the_pixels_in_whole_cells() {
        for (cells, cell) in [
            ((100, 30), (8, 16)),
            ((60, 12), (8, 16)),
            ((200, 40), (16, 32)),
        ] {
            let (x, y) = margin_cells(cells, cell);
            assert!(x > 0 && y > 0, "{cells:?}");
            let area = |columns: u16, rows: u16| {
                u32::from(columns) * u32::from(cell.0) * u32::from(rows) * u32::from(cell.1)
            };
            let grown = area(cells.0 + 2 * x, cells.1 + 2 * y);
            assert!(grown <= 2 * area(cells.0, cells.1), "{cells:?}");
        }
        // The same pixels on each side: a cell twice as tall gets half the rows.
        assert_eq!(margin_cells((100, 30), (8, 16)), (15, 7));
        assert_eq!(margin_cells((0, 30), (8, 16)), (0, 0));
    }

    #[test]
    fn a_dense_screen_gets_half_the_pixels() {
        assert_eq!(picture_size((10, 4), (8, 16)), (80, 64));
        assert_eq!(picture_size((10, 4), (16, 32)), (80, 64));
        assert_eq!(picture_size((0, 4), (8, 16)), (0, 64));
    }
}
