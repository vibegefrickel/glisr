//! An invented DEM tile for the tests, written with the `tiff` encoder.

use std::io::Cursor;

use tiff::{
    encoder::{TiffEncoder, colortype::Gray32Float},
    tags::Tag,
};

/// An invented tile of 4 × 2 pixels of 0.25° from 10° E and 51° N: the value of a pixel is
/// `100 * row + 10 * column`.
pub(crate) fn tile() -> Vec<u8> {
    tile_from(10.0)
}

/// The same tile with its west edge at `west`.
pub(crate) fn tile_from(west: f64) -> Vec<u8> {
    let mut bytes = Cursor::new(Vec::new());
    let mut encoder = TiffEncoder::new(&mut bytes).unwrap();
    let mut image = encoder.new_image::<Gray32Float>(4, 2).unwrap();
    let scale = [0.25, 0.25, 0.0];
    let tiepoint = [0.0, 0.0, 0.0, west, 51.0, 0.0];
    image
        .encoder()
        .write_tag(Tag::ModelPixelScaleTag, &scale[..])
        .unwrap();
    image
        .encoder()
        .write_tag(Tag::ModelTiepointTag, &tiepoint[..])
        .unwrap();
    let values: Vec<f32> = (0..8)
        .map(|index| (100 * (index / 4) + 10 * (index % 4)) as f32)
        .collect();
    image.write_data(&values).unwrap();
    bytes.into_inner()
}
