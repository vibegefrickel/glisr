//! The A4 sheet of a packing list as one HTML file, pure: the name, the totals, then each
//! category with its weight and a box to tick per row, in three columns. A long list goes on to
//! the back of the page. Each page has the fixed size of A4 and hides what does not fit, so the
//! sheet never takes a third page.

use std::ops::Range;

use super::html::escape;
use crate::model::{Category, Library, List, Totals};

/// The columns of one page.
const COLUMNS: usize = 3;

/// The lines of one column: Chromium draws about 82 lines of 7 pt into the 277 mm of a column.
const COLUMN_LINES: usize = 80;

/// The lines of the head of the first page: the name, the description and the totals.
const HEAD_LINES: usize = 12;

/// The style of the pages, as the sheet of an adventure: A4 without a margin of the printer, the
/// font Berkeley Mono, and three columns per page.
const STYLE: &str = "@page { size: A4; margin: 0 }
* { box-sizing: border-box }
body { margin: 0; font: 7pt/1.3 'Berkeley Mono', 'SF Mono', Menlo, monospace; color: #000 }
.page { width: 210mm; height: 297mm; padding: 10mm; overflow: hidden; break-after: page }
.page:last-child { break-after: auto }
h1 { font-size: 14pt; margin: 0 0 1mm }
p { margin: 0 0 1mm }
.columns { column-count: 3; column-gap: 5mm; column-fill: auto; height: 100% }
.category { break-inside: avoid; margin-bottom: 2mm }
h2 { font-size: 8.5pt; margin: 0 0 0.5mm; border-bottom: 0.3mm solid #000; display: flex; justify-content: space-between }
table { width: 100%; border-collapse: collapse; table-layout: fixed }
td { padding: 0.1mm 1mm 0.1mm 0; vertical-align: top; white-space: nowrap; overflow: hidden; text-overflow: ellipsis }
td.box { width: 4mm }
td.qty { width: 6mm; text-align: right }
td.grams { width: 13mm; text-align: right }
td.mark { width: 7mm; color: #555 }
.dim { color: #555 }
";

/// The HTML of the sheet of `list`: one page, or two when the categories do not fit on one.
pub(crate) fn html(list: &List, library: &Library) -> String {
    let totals = Totals::of_list(list, library);
    let mut head = vec![format!("<h1>{}</h1>", escape(&list.name))];
    if !list.description.trim().is_empty() {
        head.push(format!(
            "<p class=\"dim\">{}</p>",
            escape(list.description.trim())
        ));
    }
    head.push(format!(
        "<p><b>{} total · {} base · {} worn · {} consumable · {} items</b></p>",
        grams(totals.total.value()),
        grams(totals.base.value()),
        grams(totals.worn.value()),
        grams(totals.consumable.value()),
        totals.items
    ));
    let (pieces, rest) = pages(&list.categories);
    let (front, back): (Vec<_>, Vec<_>) = pieces.iter().partition(|piece| piece.column < COLUMNS);
    let section = |pieces: &[&Piece<'_>], head: &str, end: &str| {
        let blocks: Vec<String> = pieces
            .iter()
            .map(|piece| category_block(piece, library))
            .collect();
        format!(
            "<section class=\"page\">{head}<div class=\"columns\">{}{end}</div></section>\n",
            blocks.concat()
        )
    };
    let mut body = section(&front, &head.concat(), "");
    if !back.is_empty() || rest > 0 {
        let end = if rest > 0 {
            format!("<p class=\"dim\">… {rest} more rows</p>")
        } else {
            String::new()
        };
        body.push_str(&section(&back, "", &end));
    }
    format!(
        "<!doctype html>\n<html lang=\"en\"><head><meta charset=\"utf-8\"><title>{}</title>\
         <style>{STYLE}</style></head><body>\n{body}</body></html>\n",
        escape(&list.name)
    )
}

/// The part of a category in one column: its rows and the column on the two pages.
struct Piece<'a> {
    category: &'a Category,
    rows: Range<usize>,
    column: usize,
}

/// The lines that column `column` holds. The head stands above the columns of the front and
/// takes its lines from each of them. The last column keeps one line for the rows that are left.
fn capacity(column: usize) -> usize {
    let head = if column < COLUMNS { HEAD_LINES } else { 0 };
    let rest = usize::from(column + 1 == 2 * COLUMNS);
    COLUMN_LINES - head - rest
}

/// The pieces of both pages and the count of the rows that do not fit, as the browser places
/// them: a category goes to the next column when it does not fit, and a category longer than a
/// column starts a column and goes on in the next one.
fn pages(categories: &[Category]) -> (Vec<Piece<'_>>, usize) {
    let mut pieces = Vec::new();
    let (mut column, mut used) = (0, 0);
    for (index, category) in categories.iter().enumerate() {
        let mut start = 0;
        while column < 2 * COLUMNS {
            // The heading, the rows and the space after the category.
            let lines = category.rows.len() - start + 2;
            let free = capacity(column) - used;
            if lines <= free {
                pieces.push(Piece {
                    category,
                    rows: start..category.rows.len(),
                    column,
                });
                used += lines;
                break;
            }
            if used == 0 {
                let end = start + free - 2;
                pieces.push(Piece {
                    category,
                    rows: start..end,
                    column,
                });
                start = end;
            }
            (column, used) = (column + 1, 0);
        }
        if column == 2 * COLUMNS {
            let rest = category.rows.len() - start
                + categories[index + 1..]
                    .iter()
                    .map(|later| later.rows.len())
                    .sum::<usize>();
            return (pieces, rest);
        }
    }
    (pieces, 0)
}

/// One piece of a category: its name and its weight, then one row per item with a box to tick,
/// the quantity, the name, the marks of a worn or consumable item and the weight of the row.
fn category_block(piece: &Piece<'_>, library: &Library) -> String {
    let category = piece.category;
    let weight = Totals::of_category(category, library).total.value();
    let rows: Vec<String> = category.rows[piece.rows.clone()]
        .iter()
        .filter_map(|row| {
            let item = library.item(row.item)?;
            let mark = match (row.flags.worn, row.flags.consumable) {
                (true, _) => "worn",
                (_, true) => "cons",
                _ => "",
            };
            let name = if item.description.trim().is_empty() {
                escape(&item.name)
            } else {
                format!(
                    "{} <span class=\"dim\">{}</span>",
                    escape(&item.name),
                    escape(item.description.trim())
                )
            };
            Some(format!(
                "<tr><td class=\"box\">☐</td><td class=\"qty\">{}×</td><td>{name}</td>\
                 <td class=\"mark\">{mark}</td><td class=\"grams\">{}</td></tr>",
                row.qty,
                grams(item.weight.value().saturating_mul(row.qty))
            ))
        })
        .collect();
    format!(
        "<div class=\"category\"><h2><span>{}</span><span>{}</span></h2><table>{}</table></div>",
        escape(&category.name),
        grams(weight),
        rows.concat()
    )
}

/// Grams with the unit.
fn grams(value: u32) -> String {
    format!("{value} g")
}

#[cfg(test)]
mod tests;
