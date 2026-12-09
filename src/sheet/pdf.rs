//! The PDF of the sheet: the font of the Mac and the hand-over of the pages of `layout` to krilla.
//! glisr ships no font file: it reads Berkeley Mono from the font folders, else Menlo
//! (`docs/SHEET-PLAN.md`, decision 2).

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, anyhow};
use krilla::{
    Data, Document,
    color::rgb,
    geom::{PathBuilder, Point, Size, Transform},
    image::Image,
    page::PageSettings,
    paint::{Fill, Stroke},
    text::{Font, TextDirection},
};
use skrifa::{
    FontRef, MetadataProvider,
    attribute::{Style, Weight},
    instance::{LocationRef, Size as FontSize},
    raw::FileRef,
};

use super::layout::{Area, Mark, PAPER_MM, Page, Text};

/// The files of Berkeley Mono in a font folder: the regular and the bold face.
const BERKELEY_MONO: (&str, &str) = ("BerkeleyMono-Regular.otf", "BerkeleyMono-Bold.otf");

/// The collection of Menlo on each Mac.
const MENLO: &str = "/System/Library/Fonts/Menlo.ttc";

/// The points of one millimetre.
const MM_PT: f32 = 72.0 / 25.4;

/// The regular and the bold face of the sheet, and the advance of one glyph in shares of the
/// font size. The font is monospaced.
#[derive(Clone)]
pub(crate) struct Fonts {
    regular: Font,
    bold: Font,
    pub(crate) advance: f64,
}

/// The fonts of the Mac: Berkeley Mono from the font folder of the user or of the system, else
/// Menlo.
pub(crate) fn fonts() -> Result<Fonts> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let folders: Vec<PathBuf> = home
        .map(|home| home.join("Library/Fonts"))
        .into_iter()
        .chain([PathBuf::from("/Library/Fonts")])
        .collect();
    fonts_in(&folders, Path::new(MENLO))
}

/// The fonts from the first folder of `folders` with both faces of Berkeley Mono, else from the
/// collection `fallback`.
fn fonts_in(folders: &[PathBuf], fallback: &Path) -> Result<Fonts> {
    for folder in folders {
        let read = |name: &str| std::fs::read(folder.join(name)).ok();
        if let (Some(regular), Some(bold)) = (read(BERKELEY_MONO.0), read(BERKELEY_MONO.1)) {
            return faces((regular, 0), (bold, 0));
        }
    }
    let collection = std::fs::read(fallback)
        .with_context(|| format!("no font for the sheet: read {}", fallback.display()))?;
    let regular = face_index(&collection, Weight::NORMAL)?;
    let bold = face_index(&collection, Weight::BOLD)?;
    faces((collection.clone(), regular), (collection, bold))
}

/// The index of the upright face of `weight` in the font file or collection `bytes`.
fn face_index(bytes: &[u8], weight: Weight) -> Result<u32> {
    let file = FileRef::new(bytes).map_err(|error| anyhow!("read the font: {error}"))?;
    let index = file
        .fonts()
        .position(|font| {
            font.is_ok_and(|font| {
                let attributes = font.attributes();
                attributes.weight == weight && attributes.style == Style::Normal
            })
        })
        .context("the font has no such face")?;
    u32::try_from(index).context("the font has too many faces")
}

/// The two faces from their bytes and indexes, with the advance of the regular face.
fn faces(
    (regular, regular_index): (Vec<u8>, u32),
    (bold, bold_index): (Vec<u8>, u32),
) -> Result<Fonts> {
    let advance = advance(&regular, regular_index).context("the font has no digit zero")?;
    let font = |bytes: Vec<u8>, index: u32| {
        Font::new(Data::from(bytes), index).context("krilla cannot read the font")
    };
    Ok(Fonts {
        regular: font(regular, regular_index)?,
        bold: font(bold, bold_index)?,
        advance,
    })
}

/// The advance of the digit zero in shares of the font size.
fn advance(bytes: &[u8], index: u32) -> Option<f64> {
    let font = FontRef::from_index(bytes, index).ok()?;
    let glyph = font.charmap().map('0')?;
    let width = font
        .glyph_metrics(FontSize::unscaled(), LocationRef::default())
        .advance_width(glyph)?;
    let units = font
        .metrics(FontSize::unscaled(), LocationRef::default())
        .units_per_em;
    (units > 0).then(|| f64::from(width) / f64::from(units))
}

/// The PDF of `pages` in `fonts`. `pictures` holds the PNG of each map by its section.
pub(crate) fn pdf(pages: &[Page], fonts: &Fonts, pictures: &[Option<Vec<u8>>]) -> Result<Vec<u8>> {
    let mut document = Document::new();
    let settings =
        PageSettings::from_wh(mm(PAPER_MM.0), mm(PAPER_MM.1)).context("the page size")?;
    for page in pages {
        let mut started = document.start_page_with(settings.clone());
        let mut surface = started.surface();
        for mark in &page.marks {
            match mark {
                Mark::Text(text) => draw_text(&mut surface, fonts, text),
                Mark::Line {
                    points,
                    width,
                    color,
                } => draw_line(&mut surface, points, *width, *color),
                Mark::Rectangle { area, fill, border } => {
                    draw_rectangle(&mut surface, *area, *fill, *border);
                }
                Mark::Picture { index, area } => {
                    let png = pictures.get(*index).and_then(Option::as_ref);
                    if let Some(png) = png {
                        draw_picture(&mut surface, png, *area)?;
                    }
                }
            }
        }
        surface.finish();
        started.finish();
    }
    document
        .finish()
        .map_err(|error| anyhow!("write the PDF: {error:?}"))
}

/// Millimetres in points.
fn mm(value: f64) -> f32 {
    // The pages are 297 mm high at most, far inside the range of f32.
    #[expect(clippy::cast_possible_truncation, reason = "a length on an A4 page")]
    let value = value as f32;
    value * MM_PT
}

/// The paint of `color`.
fn paint(color: [u8; 3]) -> krilla::paint::Paint {
    rgb::Color::new(color[0], color[1], color[2]).into()
}

/// Draws one text in its face, size and colour.
fn draw_text(surface: &mut krilla::surface::Surface<'_>, fonts: &Fonts, text: &Text) {
    let font = if text.bold {
        &fonts.bold
    } else {
        &fonts.regular
    };
    surface.set_stroke(None);
    surface.set_fill(Some(Fill {
        paint: paint(text.color),
        ..Fill::default()
    }));
    #[expect(clippy::cast_possible_truncation, reason = "a font size in points")]
    let size = text.size as f32;
    surface.draw_text(
        Point::from_xy(mm(text.x), mm(text.y)),
        font.clone(),
        size,
        &text.string,
        false,
        TextDirection::Auto,
    );
}

/// Draws a line through `points`.
fn draw_line(
    surface: &mut krilla::surface::Surface<'_>,
    points: &[(f64, f64)],
    width: f64,
    color: [u8; 3],
) {
    let mut builder = PathBuilder::new();
    for (index, &(x, y)) in points.iter().enumerate() {
        if index == 0 {
            builder.move_to(mm(x), mm(y));
        } else {
            builder.line_to(mm(x), mm(y));
        }
    }
    let Some(path) = builder.finish() else {
        return;
    };
    surface.set_fill(None);
    surface.set_stroke(Some(Stroke {
        paint: paint(color),
        width: mm(width),
        ..Stroke::default()
    }));
    surface.draw_path(&path);
}

/// Draws a box with its fill and its black border.
fn draw_rectangle(
    surface: &mut krilla::surface::Surface<'_>,
    area: Area,
    fill: Option<[u8; 3]>,
    border: f64,
) {
    let mut builder = PathBuilder::new();
    let (left, top) = (mm(area.left), mm(area.top));
    let (right, bottom) = (mm(area.left + area.width), mm(area.top + area.height));
    builder.move_to(left, top);
    builder.line_to(right, top);
    builder.line_to(right, bottom);
    builder.line_to(left, bottom);
    builder.close();
    let Some(path) = builder.finish() else {
        return;
    };
    surface.set_fill(fill.map(|color| Fill {
        paint: paint(color),
        ..Fill::default()
    }));
    surface.set_stroke((border > 0.0).then(|| Stroke {
        paint: paint([0, 0, 0]),
        width: mm(border),
        ..Stroke::default()
    }));
    surface.draw_path(&path);
}

/// Draws the PNG `png` into `area`.
fn draw_picture(surface: &mut krilla::surface::Surface<'_>, png: &[u8], area: Area) -> Result<()> {
    let image = Image::from_png(Data::from(png.to_vec()), true)
        .map_err(|error| anyhow!("read the map picture: {error}"))?;
    let size = Size::from_wh(mm(area.width), mm(area.height)).context("the map size")?;
    surface.push_transform(&Transform::from_translate(mm(area.left), mm(area.top)));
    surface.draw_image(image, size);
    surface.pop();
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::sheet::layout::MARGIN_MM;

    /// The fonts of Menlo, or `None` on a system without it: the test then passes untested.
    pub(crate) fn menlo() -> Option<Fonts> {
        fonts_in(&[], Path::new(MENLO)).ok()
    }

    /// The pages of `pdf` by their dictionaries: `/Type/Page`, not `/Type/Pages`.
    pub(crate) fn page_count(pdf: &[u8]) -> usize {
        let key = b"/Type/Page";
        pdf.windows(key.len() + 1)
            .filter(|window| window.starts_with(key) && window[key.len()] != b's')
            .count()
    }

    /// Two pages: texts in both faces, a line, a box and a map picture.
    fn two_pages() -> Vec<Page> {
        let text = |bold: bool, text: &str| {
            Mark::Text(Text {
                x: MARGIN_MM,
                y: 20.0,
                size: 8.0,
                bold,
                color: [0, 0, 0],
                string: text.to_owned(),
            })
        };
        let area = Area {
            left: MARGIN_MM,
            top: 30.0,
            width: 50.0,
            height: 20.0,
        };
        let first = Page {
            marks: vec![
                Mark::Picture { index: 0, area },
                Mark::Picture { index: 1, area },
                Mark::Rectangle {
                    area,
                    fill: Some([0xff; 3]),
                    border: 0.3,
                },
                Mark::Line {
                    points: vec![(10.0, 60.0), (100.0, 60.0)],
                    width: 0.3,
                    color: [0xcc; 3],
                },
                Mark::Line {
                    points: Vec::new(),
                    width: 0.3,
                    color: [0xcc; 3],
                },
                text(true, "Ridge & Valley"),
            ],
        };
        let second = Page {
            marks: vec![text(false, "1  2.0  tap  Hut tap")],
        };
        vec![first, second]
    }

    /// A grey PNG of 4 × 2 pixels.
    fn png() -> Vec<u8> {
        let mut bytes = Vec::new();
        image::RgbImage::from_pixel(4, 2, image::Rgb([200, 200, 200]))
            .write_to(
                &mut std::io::Cursor::new(&mut bytes),
                image::ImageFormat::Png,
            )
            .unwrap();
        bytes
    }

    #[test]
    fn menlo_gives_its_regular_and_its_bold_face_and_the_advance_of_a_glyph() {
        let Ok(collection) = std::fs::read(MENLO) else {
            return;
        };
        let regular = face_index(&collection, Weight::NORMAL).unwrap();
        let bold = face_index(&collection, Weight::BOLD).unwrap();
        assert_ne!(regular, bold);
        let advance = advance(&collection, regular).unwrap();
        assert!((advance - 0.6).abs() < 0.01, "{advance}");
        face_index(&collection, Weight::new(123.0)).unwrap_err();
        face_index(b"no font", Weight::NORMAL).unwrap_err();
    }

    #[test]
    fn berkeley_mono_in_a_font_folder_comes_before_the_fallback() {
        let Ok(collection) = std::fs::read(MENLO) else {
            return;
        };
        let dir = tempfile::tempdir().unwrap();
        let folders = [dir.path().join("empty"), dir.path().join("fonts")];
        std::fs::create_dir_all(&folders[1]).unwrap();
        for name in [BERKELEY_MONO.0, BERKELEY_MONO.1] {
            std::fs::write(folders[1].join(name), &collection).unwrap();
        }
        // The fallback is missing, so only the folder can give the fonts.
        let fonts = fonts_in(&folders, &dir.path().join("missing.ttc")).unwrap();
        assert!(fonts.advance > 0.0);
        let error = fonts_in(&folders[..1], &dir.path().join("missing.ttc"))
            .err()
            .unwrap();
        assert!(
            error.to_string().starts_with("no font for the sheet"),
            "{error}"
        );
    }

    #[test]
    fn the_pdf_holds_one_page_per_layout_page_with_the_map_picture() {
        let Some(fonts) = menlo() else {
            return;
        };
        let bytes = pdf(&two_pages(), &fonts, &[Some(png()), None]).unwrap();
        assert!(bytes.starts_with(b"%PDF"));
        assert_eq!(page_count(&bytes), 2);
        let broken = pdf(&two_pages(), &fonts, &[Some(b"no png".to_vec())]);
        assert!(broken.unwrap_err().to_string().contains("map picture"));
    }

    #[test]
    fn the_fonts_of_this_mac_embed_in_a_pdf() {
        // Berkeley Mono (CFF outlines) where the Mac has it, else Menlo (a collection).
        let Ok(fonts) = fonts() else {
            return;
        };
        let bytes = pdf(&two_pages(), &fonts, &[]).unwrap();
        assert_eq!(page_count(&bytes), 2);
        assert!(
            bytes.windows(9).any(|window| window == b"/FontFile"),
            "an embedded font"
        );
    }
}
