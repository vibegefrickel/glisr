//! The tile map of the Routes tab: the tile math (`tiles`), the servers and their attribution
//! (`layer`), the tile cache with its cap (`cache`), the fetch through the cache (`fetch`) and
//! the picture with the tracks and the protected areas (`render`).

pub(crate) mod cache;
pub(crate) mod fetch;
pub(crate) mod layer;
pub(crate) mod render;
pub(crate) mod tiles;

use tuilibr::pictures::shape::copies::Bitmap;

use crate::model::{AdventureId, Coordinate, MapLayer, TrackKind};

/// One track in the picture, in the order of the draw.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Stroke {
    pub(crate) kind: TrackKind,
    pub(crate) bright: bool,
    /// The track of the view gets the marks of its start and its end.
    pub(crate) marked: bool,
}

/// A section of a protected area along a track, in metres.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Mark {
    pub(crate) kind: TrackKind,
    pub(crate) from_m: u32,
    pub(crate) to_m: u32,
    /// One of the four classes of the "no night" mark.
    pub(crate) no_night: bool,
}

/// A POI on the map. The POI in the centre after Enter gets a larger dot.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Pin {
    pub(crate) at: Coordinate,
    pub(crate) focused: bool,
}

/// What a map picture shows. Two equal specs give the same picture, so the picture of a spec
/// renders one time.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct MapSpec {
    pub(crate) adventure: AdventureId,
    pub(crate) layer: MapLayer,
    pub(crate) frame: tiles::MapFrame,
    /// The tracks in the order of the draw, the track of the view last.
    pub(crate) strokes: Vec<Stroke>,
    /// `ga` over a box in Germany: the overlay of the BfN.
    pub(crate) overlay: bool,
    /// `ga`: the sections of the areas along the track of the view.
    pub(crate) marks: Vec<Mark>,
    /// The POIs along the track of the view.
    pub(crate) pins: Vec<Pin>,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dense_screen_gets_half_the_pixels() {
        assert_eq!(picture_size((10, 4), (8, 16)), (80, 64));
        assert_eq!(picture_size((10, 4), (16, 32)), (80, 64));
        assert_eq!(picture_size((0, 4), (8, 16)), (0, 64));
    }
}
