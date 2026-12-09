//! The A4 checklist of a packing list, pure: the pages for the writer of `sheet::pdf`. The first
//! page starts with the name, the description, the totals and the weight chart of the categories
//! in their colours of the Gear tab. Then each category follows with its weight and one row per
//! item with a box to tick, in one column across the page. No row is cut: a long list goes on
//! to further pages, and each page before the last says `turn over →` at the bottom right, for
//! the print on both sides. A category that does not fit the rest of a page starts the next
//! one, and only a category longer than a page goes on with its heading and `(cont.)`.

use super::{
    content::PAGE_MM,
    layout::{Area, BLACK, Canvas, GREY, MARGIN_MM, Mark, Page},
    sections::MAP_WIDTH_MM,
};
use crate::{
    model::{Category, Library, List, Row, Totals},
    tui::gear::colors::category_color,
};

/// The height of one line. It is lower than the 3.53 mm of the adventure sheet, so the longest
/// list of the maintainer, 129 rows in 9 categories, fits on both sides of one sheet.
const LINE_MM: f64 = 3.2;

/// The mark at the bottom right of each page before the last.
const TURN_OVER: &str = "turn over →";

/// The lines of the head of the first page: the name, the description and the totals.
const HEAD_LINES: usize = 5;

/// The most bars of the weight chart, so the first page keeps room for the checklist.
const CHART_MOST: usize = 30;

/// The height of a bar in shares of a line.
const BAR_SHARE: f64 = 0.65;

/// The font size of the name of the list.
const NAME_PT: f64 = 14.0;

/// The font size of every other text.
const ROW_PT: f64 = 7.0;

/// The side of the box to tick, and the width of its border and of the rule under a heading.
const BOX_MM: f64 = 2.2;
const BOX_BORDER_MM: f64 = 0.2;
const RULE_MM: f64 = 0.3;

/// The characters of the quantity, of the mark of a worn or consumable item and of the grams.
/// shortcut: a row of 100 kg or more covers one character of its name, which no gear weighs.
const QUANTITY_CHARACTERS: usize = 3;
const MARK_CHARACTERS: usize = 4;
const GRAMS_CHARACTERS: usize = 7;

/// One line of a column.
#[derive(Debug, Clone, Copy)]
enum Entry<'a> {
    /// The heading of a category, with `(cont.)` where the category goes on.
    Heading(&'a Category, bool),
    Item(&'a Row),
}

/// The column of one page: each entry with its line.
type Column<'a> = Vec<(usize, Entry<'a>)>;

/// The lines of one page: the content box in lines of `LINE_MM`, without the last line, which
/// keeps `TURN_OVER`.
fn column_lines() -> usize {
    tuilibr::cells::trunc_to_usize(PAGE_MM / LINE_MM) - 1
}

/// The lines that the column of page `page` holds: the `first` lines of the head and the chart
/// come off the first page.
fn capacity(page: usize, first: usize) -> usize {
    let head = if page == 0 { first } else { 0 };
    column_lines() - head
}

/// The lines of the head and the chart on the first page: a bar per category and a free line.
fn first_lines(list: &List) -> usize {
    let bars = list.categories.len().min(CHART_MOST);
    HEAD_LINES + if bars == 0 { 0 } else { bars + 1 }
}

/// The width of the column: the content box of the page.
const fn column_mm() -> f64 {
    MAP_WIDTH_MM
}

/// The pages of the checklist of `list` for a font with `advance`.
pub(crate) fn pages(list: &List, library: &Library, advance: f64) -> Vec<Page> {
    let first = first_lines(list);
    let columns = columns(list, library, first);
    let last = columns.len() - 1;
    columns
        .iter()
        .enumerate()
        .map(|(page, column)| {
            let mut canvas = Canvas::new(advance);
            if page == 0 {
                head(&mut canvas, list, library);
                chart(&mut canvas, list, library);
            }
            let top = if page == 0 {
                MARGIN_MM + first as f64 * LINE_MM
            } else {
                MARGIN_MM
            };
            for &(line, entry) in column {
                let y = top + (line as f64 + 0.8) * LINE_MM;
                draw(&mut canvas, (MARGIN_MM, y), entry, library);
            }
            if page < last {
                let bottom = (MARGIN_MM + column_mm(), MARGIN_MM + PAGE_MM - 0.5);
                canvas.right(bottom, (ROW_PT, true, BLACK), TURN_OVER);
            }
            canvas.page()
        })
        .collect()
}

/// The head: the name, the description in grey and the totals in bold.
fn head(canvas: &mut Canvas, list: &List, library: &Library) {
    let totals = Totals::of_list(list, library);
    let name = canvas.fit(&list.name, MAP_WIDTH_MM, NAME_PT);
    canvas.text((MARGIN_MM, MARGIN_MM + 5.0), (NAME_PT, true, BLACK), &name);
    let mut y = MARGIN_MM + 5.0;
    let description = list.description.trim();
    if !description.is_empty() {
        y += LINE_MM + 1.0;
        let description = canvas.fit(description, MAP_WIDTH_MM, ROW_PT);
        canvas.text((MARGIN_MM, y), (ROW_PT, false, GREY), &description);
    }
    let line = format!(
        "{} total · {} base · {} worn · {} consumable · {} items",
        grams(totals.total.value()),
        grams(totals.base.value()),
        grams(totals.worn.value()),
        grams(totals.consumable.value()),
        totals.items
    );
    let line = canvas.fit(&line, MAP_WIDTH_MM, ROW_PT);
    canvas.text((MARGIN_MM, y + LINE_MM + 1.0), (ROW_PT, true, BLACK), &line);
}

/// The weight chart under the head: per category its name, a bar in its colour of the Gear tab,
/// the longest bar the widest, and its weight in grams.
fn chart(canvas: &mut Canvas, list: &List, library: &Library) {
    let shown = &list.categories[..list.categories.len().min(CHART_MOST)];
    let weights: Vec<u32> = shown
        .iter()
        .map(|category| Totals::of_category(category, library).total.value())
        .collect();
    let longest = weights.iter().copied().max().unwrap_or_default();
    let glyph = canvas.width(1, ROW_PT);
    let name_characters = shown
        .iter()
        .map(|category| category.name.chars().count())
        .max()
        .unwrap_or_default();
    let name_mm = canvas
        .width(name_characters, ROW_PT)
        .min(MAP_WIDTH_MM / 3.0);
    let texts: Vec<String> = weights.iter().map(|&weight| grams(weight)).collect();
    let widest = texts.iter().map(|text| text.chars().count()).max();
    let weight_mm = canvas.width(widest.unwrap_or_default(), ROW_PT);
    let bar_left = MARGIN_MM + name_mm + glyph;
    let bar_mm = MAP_WIDTH_MM - name_mm - weight_mm - 2.0 * glyph;
    let top = MARGIN_MM + HEAD_LINES as f64 * LINE_MM;
    for (position, ((category, &weight), text)) in
        shown.iter().zip(&weights).zip(&texts).enumerate()
    {
        let line_top = top + position as f64 * LINE_MM;
        let y = line_top + 0.8 * LINE_MM;
        let name = canvas.fit(&category.name, name_mm, ROW_PT);
        canvas.text((MARGIN_MM, y), (ROW_PT, false, BLACK), &name);
        if weight > 0 && longest > 0 {
            canvas.marks.push(Mark::Rectangle {
                area: Area {
                    left: bar_left,
                    top: line_top + (1.0 - BAR_SHARE) / 2.0 * LINE_MM,
                    width: bar_mm * f64::from(weight) / f64::from(longest),
                    height: BAR_SHARE * LINE_MM,
                },
                fill: Some(rgb(category_color(position))),
                border: 0.0,
            });
        }
        let right = MARGIN_MM + MAP_WIDTH_MM;
        canvas.right((right, y), (ROW_PT, false, BLACK), text);
    }
}

/// The red, green and blue of a colour of the terminal, black for a colour without them.
const fn rgb(color: ratatui::style::Color) -> [u8; 3] {
    match color {
        ratatui::style::Color::Rgb(red, green, blue) => [red, green, blue],
        _ => BLACK,
    }
}

/// The categories of `list` filled into the columns of the pages, with the rows of the items
/// that the library holds.
fn columns<'a>(list: &'a List, library: &Library, first: usize) -> Vec<Column<'a>> {
    let mut columns: Vec<Column<'a>> = vec![Vec::new()];
    let mut used = 0;
    for category in &list.categories {
        let rows: Vec<&Row> = category
            .rows
            .iter()
            .filter(|row| library.item(row.item).is_some())
            .collect();
        // A free line above the heading, except at the top of a column.
        let blank = usize::from(used > 0);
        if used > 0 && used + blank + 1 + rows.len() > capacity(columns.len() - 1, first) {
            columns.push(Vec::new());
            used = 0;
        }
        used += usize::from(used > 0);
        push(&mut columns, &mut used, Entry::Heading(category, false));
        for row in rows {
            if used + 1 > capacity(columns.len() - 1, first) {
                columns.push(Vec::new());
                used = 0;
                push(&mut columns, &mut used, Entry::Heading(category, true));
            }
            push(&mut columns, &mut used, Entry::Item(row));
        }
    }
    columns
}

/// Puts `entry` on the line `used` of the last column.
fn push<'a>(columns: &mut [Column<'a>], used: &mut usize, entry: Entry<'a>) {
    if let Some(column) = columns.last_mut() {
        column.push((*used, entry));
        *used += 1;
    }
}

/// Draws one entry at `left` on the baseline `y`.
fn draw(canvas: &mut Canvas, (left, y): (f64, f64), entry: Entry<'_>, library: &Library) {
    let right = left + column_mm();
    match entry {
        Entry::Heading(category, cont) => {
            // The heading and its rule sit higher in their line, so the rule keeps a gap of
            // about 1 mm to the box of the first row.
            let y = y - 0.2 * LINE_MM;
            let weight = grams(Totals::of_category(category, library).total.value());
            canvas.right((right, y), (ROW_PT, true, BLACK), &weight);
            let name = if cont {
                format!("{} (cont.)", category.name)
            } else {
                category.name.clone()
            };
            let room = column_mm() - canvas.width(weight.chars().count() + 1, ROW_PT);
            let name = canvas.fit(&name, room, ROW_PT);
            canvas.text((left, y), (ROW_PT, true, BLACK), &name);
            let rule = y + 0.2 * LINE_MM;
            canvas.line(vec![(left, rule), (right, rule)], RULE_MM, BLACK);
        }
        Entry::Item(row) => item_row(canvas, (left, y, right), row, library),
    }
}

/// One row of one line: the box to tick, the quantity, the name and the description in grey,
/// the mark of a worn or consumable item and the grams. Only the name and the description get
/// cut, and a row without a mark gives the room of the mark to them.
fn item_row(canvas: &mut Canvas, (left, y, right): (f64, f64, f64), row: &Row, library: &Library) {
    let Some(item) = library.item(row.item) else {
        return;
    };
    let glyph = canvas.width(1, ROW_PT);
    canvas.marks.push(Mark::Rectangle {
        area: Area {
            left,
            top: y - BOX_MM,
            width: BOX_MM,
            height: BOX_MM,
        },
        fill: None,
        border: BOX_BORDER_MM,
    });
    let quantity_right = left + BOX_MM + glyph * QUANTITY_CHARACTERS as f64;
    let style = (ROW_PT, false, BLACK);
    canvas.right((quantity_right, y), style, &format!("{}×", row.qty));
    let weight = grams(item.weight.value().saturating_mul(row.qty));
    canvas.right((right, y), style, &weight);
    let mark_left = right - glyph * (GRAMS_CHARACTERS + 1 + MARK_CHARACTERS) as f64;
    let mark = match (row.flags.worn, row.flags.consumable) {
        (true, _) => "worn",
        (_, true) => "cons",
        _ => "",
    };
    canvas.text((mark_left, y), (ROW_PT, false, GREY), mark);
    let name_left = quantity_right + glyph;
    // A row without a mark gives its room to the name.
    let end = if mark.is_empty() {
        right - glyph * (GRAMS_CHARACTERS + 1) as f64
    } else {
        mark_left - glyph
    };
    let room = end - name_left;
    let name = canvas.fit(&item.name, room, ROW_PT);
    canvas.text((name_left, y), style, &name);
    let used = canvas.width(name.chars().count() + 1, ROW_PT);
    let description = canvas.fit(item.description.trim(), room - used, ROW_PT);
    canvas.text((name_left + used, y), (ROW_PT, false, GREY), &description);
}

/// Grams with the unit.
fn grams(value: u32) -> String {
    format!("{value} g")
}

#[cfg(test)]
mod tests;
