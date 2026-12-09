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

/// A row shows the distance from the track from this many metres.
const FAR_M: u32 = 200;

/// The columns of a list page: two, so each row has room for its distance from the track.
const COLUMNS: usize = 2;

/// The characters of the number and of the km of a row, each right aligned: the km holds
/// `1234.5` of a track of 1000 km or more.
const NUMBER_CHARACTERS: usize = 3;
const KM_CHARACTERS: usize = 6;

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
    columns(content)
        .chunks(COLUMNS)
        .filter(|page| page.iter().any(|column| !column.is_empty()))
        .map(|page| {
            let mut canvas = Canvas::new(advance);
            for (index, column) in page.iter().enumerate() {
                let left = MARGIN_MM + index as f64 * (column_mm() + COLUMN_GAP_MM);
                for (line, entry) in column {
                    let y = MARGIN_MM + (*line as f64 + 0.8) * LINE_MM;
                    draw(&mut canvas, (left, y), entry);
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
fn draw(canvas: &mut Canvas, (left, y): (f64, f64), entry: &Entry<'_>) {
    let width = column_mm();
    let glyph = canvas.width(1, ROW_PT);
    let km_right = left + glyph * (NUMBER_CHARACTERS + 1 + KM_CHARACTERS) as f64;
    match entry {
        Entry::Heading(text) => {
            let text = canvas.fit(text, width, ROW_PT);
            canvas.text((left, y), (ROW_PT, true, BLACK), &text);
        }
        Entry::Gap(gap) => {
            let what = if gap.first {
                "to the first water"
            } else {
                "without water"
            };
            let span = format!(
                "{}–{}",
                tracks::km_number(gap.from_m),
                tracks::km_number(gap.to_m)
            );
            let at = left + glyph * (NUMBER_CHARACTERS + 1) as f64;
            canvas.text((at, y), (ROW_PT, false, BLACK), &span);
            let text = format!("{} {what}", tracks::kilometres(gap.to_m - gap.from_m));
            let after = at + canvas.width(span.chars().count() + 1, ROW_PT);
            let text = canvas.fit(&text, left + width - after, ROW_PT);
            canvas.text((after, y), (ROW_PT, false, BLACK), &text);
        }
        Entry::Poi(row) => poi_row(canvas, (left, y, km_right), row),
    }
}

/// One row of one line: the number in bold, the km, the kind with its count in grey, the names,
/// and the distance from the track when it is more than `FAR_M`. Only the names get cut.
fn poi_row(canvas: &mut Canvas, (left, y, km_right): (f64, f64, f64), row: &Row<'_>) {
    let Some(first) = row.pois.first() else {
        return;
    };
    let glyph = canvas.width(1, ROW_PT);
    let right = left + column_mm();
    let number_right = left + glyph * NUMBER_CHARACTERS as f64;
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
    let far = (off > FAR_M).then(|| distance(off));
    let far_room = far
        .as_ref()
        .map_or(0.0, |far| canvas.width(far.chars().count() + 1, ROW_PT));
    if let Some(far) = &far {
        canvas.right((right, y), (ROW_PT, false, GREY), far);
    }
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
