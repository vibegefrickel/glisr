//! The read of one Copernicus DEM tile: a `GeoTIFF` with float32 pixels. The tags
//! `ModelPixelScale` and `ModelTiepoint` give the grid.

use std::io::{Read, Seek};

use anyhow::{Context, bail, ensure};
use tiff::{
    decoder::{Decoder, DecodingResult},
    tags::Tag,
};

use super::grid::Grid;

/// Decodes the tile in `source` into its grid.
pub(super) fn decode(source: impl Read + Seek) -> anyhow::Result<Grid> {
    let mut decoder = Decoder::new(source).context("read the TIFF header")?;
    let (width, height) = decoder.dimensions().context("read the size")?;
    let scale = decoder
        .get_tag_f64_vec(Tag::ModelPixelScaleTag)
        .context("read ModelPixelScale")?;
    let tiepoint = decoder
        .get_tag_f64_vec(Tag::ModelTiepointTag)
        .context("read ModelTiepoint")?;
    ensure!(
        scale.len() >= 2 && tiepoint.len() >= 5,
        "the GeoTIFF tags are too short"
    );
    // GTRasterTypeGeoKey is PixelIsPoint (2): the tiepoint is the centre of pixel (0, 0), so the
    // grid reads the pixels as points, without a half-pixel shift.
    // The tiepoint ties the raster point (i, j) to the world point (x, y): the pixel (0, 0) here.
    ensure!(
        tiepoint[0] == 0.0 && tiepoint[1] == 0.0,
        "the tiepoint is not the first pixel"
    );
    let DecodingResult::F32(values) = decoder.read_image().context("decode the pixels")? else {
        bail!("the pixels are no float32");
    };
    Ok(Grid {
        west: tiepoint[3],
        north: tiepoint[4],
        step_longitude: scale[0],
        step_latitude: scale[1],
        width: usize::try_from(width)?,
        height: usize::try_from(height)?,
        values,
    })
}
