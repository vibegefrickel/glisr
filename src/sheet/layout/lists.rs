//! The list pages: every row of the track in the order Water, Water gaps, Food and resupply, Stay
//! and go, in two columns of the same width per page. Each row has one line, and no list is cut.
//! A heading keeps at least one row under it, and a list that goes on on a new page repeats its
//! heading with `(cont.)`.

use super::{BLACK, COLUMN_GAP_MM, Canvas, GREY, MARGIN_MM, Page, ROW_PT};
use crate::{
    model::PoiGroup,
    sheet::{
        content::{Content, Gap, LINE_MM, PAGE_MM, Row},
        sections::MAP_WIDTH_MM,
    },
    tracks,
};

/// The columns of a list page: two, so each row has room for its distance from the track.
const COLUMNS: usize = 2;

/// The characters of the number and of the km of the widest row of a sheet, so the columns of
/// a short track stay narrow.
#[derive(Debug, Clone, Copy)]
struct Widths {
    number: usize,
    km: usize,
}

impl Widths {
    /// The widths of the rows and the gaps of `content`.
    fn of(content: &Content<'_>) -> Self {
        let km = |metres: u32| tracks::km_number(metres).chars().count();
        Self {
            number: content
                .rows
                .iter()
                .map(|row| row.number.to_string().len())
                .max()
                .unwrap_or(1),
            km: content
                .rows
                .iter()
                .map(|row| km(row.at_m()))
                .chain(content.gaps.iter().map(|gap| km(gap.to_m)))
                .max()
                .unwrap_or(1),
        }
    }
}

/// One line of a list column.
#[derive(Debug, Clone)]
enum Entry<'a> {
    Heading(String),
    Poi(&'a Row<'a>),
    Gap(Gap),
}

/// One column: each entry with its line.
type Column<'a> = Vec<(usize, Entry<'a>)>;

/// The lines of one column: the content box of a page in lines of 8 pt.
fn column_lines() -> usize {
    tuilibr::cells::trunc_to_usize(PAGE_MM / LINE_MM)
}

/// The width of one column.
fn column_mm() -> f64 {
    (MAP_WIDTH_MM - COLUMN_GAP_MM) / COLUMNS as f64
}

/// The list pages of `content`, none without a row.
pub(super) fn pages(content: &Content<'_>, advance: f64) -> Vec<Page> {
    let widths = Widths::of(content);
    columns(content)
        .chunks(COLUMNS)
        .filter(|page| page.iter().any(|column| !column.is_empty()))
        .map(|page| {
            let mut canvas = Canvas::new(advance);
            for (index, column) in page.iter().enumerate() {
                let left = MARGIN_MM + index as f64 * (column_mm() + COLUMN_GAP_MM);
                for (line, entry) in column {
                    let y = MARGIN_MM + (*line as f64 + 0.8) * LINE_MM;
                    draw(&mut canvas, (left, y), widths, entry);
                }
            }
            canvas.page()
        })
        .collect()
}

/// The lists of `content` filled into columns of `column_lines`.
fn columns<'a>(content: &'a Content<'a>) -> Vec<Column<'a>> {
    let rows_of = |group: PoiGroup| -> Vec<Entry<'_>> {
        content
            .rows
            .iter()
            .filter(|row| row.group() == Some(group))
            .map(Entry::Poi)
            .collect()
    };
    let gaps = content.gaps.iter().copied().map(Entry::Gap).collect();
    let lists = [
        ("Water", rows_of(PoiGroup::Water)),
        ("Water gaps", gaps),
        ("Food and resupply", rows_of(PoiGroup::Food)),
        ("Stay and go", rows_of(PoiGroup::StayAndGo)),
    ];
    let most = column_lines();
    let mut columns: Vec<Column<'a>> = vec![Vec::new()];
    let mut used = 0;
    for (title, rows) in lists {
        for (index, row) in rows.into_iter().enumerate() {
            // A heading takes a free line above it, except at the top of a column, and keeps
            // one row under it.
            let heading = |used: usize| usize::from(used > 0) + 1;
            let need = if index == 0 { heading(used) + 1 } else { 1 };
            if used + need > most {
                columns.push(Vec::new());
                used = 0;
            }
            let new_page = used == 0 && columns.len() % COLUMNS == 1;
            let Some(column) = columns.last_mut() else {
                continue;
            };
            if index == 0 || new_page {
                let text = if index == 0 {
                    title.to_owned()
                } else {
                    format!("{title} (cont.)")
                };
                used += heading(used);
                column.push((used - 1, Entry::Heading(text)));
            }
            column.push((used, row));
            used += 1;
        }
    }
    columns
}

/// Draws one entry at `left` on the baseline `y`.
fn draw(canvas: &mut Canvas, (left, y): (f64, f64), widths: Widths, entry: &Entry<'_>) {
    let width = column_mm();
    let glyph = canvas.width(1, ROW_PT);
    let number_right = left + glyph * widths.number as f64;
    let km_right = number_right + glyph * (1 + widths.km) as f64;
    match entry {
        Entry::Heading(text) => {
            let text = canvas.fit(text, width, ROW_PT);
            canvas.text((left, y), (ROW_PT, true, BLACK), &text);
        }
        Entry::Gap(gap) => {
            let what = if gap.first {
                "to the first water"
            } else if gap.last {
                "after the last water"
            } else {
                "without water"
            };
            // The start km stands in the km column of the POI rows, the end km and the length
            // in columns of the same width, so the rows of the gaps line up.
            let km = widths.km;
            canvas.right(
                (km_right, y),
                (ROW_PT, false, BLACK),
                &tracks::km_number(gap.from_m),
            );
            let to = format!("–{:>km$}", tracks::km_number(gap.to_m));
            canvas.text((km_right, y), (ROW_PT, false, BLACK), &to);
            let length = format!("{:>km$} km", tracks::km_number(gap.to_m - gap.from_m));
            let length_left = km_right + glyph * (km + 2) as f64;
            canvas.text((length_left, y), (ROW_PT, false, BLACK), &length);
            let what_left = length_left + glyph * (km + 4) as f64;
            let what = canvas.fit(what, left + width - what_left, ROW_PT);
            canvas.text((what_left, y), (ROW_PT, false, GREY), &what);
        }
        Entry::Poi(row) => poi_row(canvas, (left, y), (number_right, km_right), row),
    }
}

/// One row of one line: the number in bold, the km, the kind with its count in grey, the names,
/// and the distance from the track. Only the names get cut.
fn poi_row(
    canvas: &mut Canvas,
    (left, y): (f64, f64),
    (number_right, km_right): (f64, f64),
    row: &Row<'_>,
) {
    let Some(first) = row.pois.first() else {
        return;
    };
    let glyph = canvas.width(1, ROW_PT);
    let right = left + column_mm();
    canvas.right(
        (number_right, y),
        (ROW_PT, true, BLACK),
        &row.number.to_string(),
    );
    canvas.right(
        (km_right, y),
        (ROW_PT, false, BLACK),
        &tracks::km_number(first.at_m),
    );
    let kind = if row.pois.len() > 1 {
        format!("{}× {}", row.pois.len(), first.category.short())
    } else {
        first.category.short().to_owned()
    };
    let kind_left = km_right + glyph;
    canvas.text((kind_left, y), (ROW_PT, false, GREY), &kind);
    let off = row
        .pois
        .iter()
        .map(|poi| poi.off_m)
        .min()
        .unwrap_or_default();
    let far = distance(off);
    let far_room = canvas.width(far.chars().count() + 1, ROW_PT);
    canvas.right((right, y), (ROW_PT, false, GREY), &far);
    let names: Vec<&str> = row
        .pois
        .iter()
        .filter_map(|poi| poi.name.as_deref())
        .collect();
    let names_left = kind_left + canvas.width(kind.chars().count() + 1, ROW_PT);
    let names = canvas.fit(&names.join(", "), right - far_room - names_left, ROW_PT);
    canvas.text((names_left, y), (ROW_PT, false, BLACK), &names);
}

/// A distance in metres below 1 km, else in km with one decimal.
fn distance(metres: u32) -> String {
    if metres < 1000 {
        format!("{metres} m")
    } else {
        tracks::kilometres(metres)
    }
}
