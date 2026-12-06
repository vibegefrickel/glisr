//! The A4 sheet of a packing list as one HTML file, pure: the name, the totals, then each
//! category with its weight and a box to tick per row, in three columns. A long list goes on to
//! the back of the page. Each page has the fixed size of A4 and hides what does not fit, so the
//! sheet never takes a third page.

use super::html::escape;
use crate::model::{Category, Library, List, Totals};

/// The lines of three columns of one page: about 90 lines a column at 7 pt.
const PAGE_LINES: usize = 3 * 88;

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
    let (front, back) = pages(&list.categories);
    let section = |categories: &[&Category], head: &str| {
        let blocks: Vec<String> = categories
            .iter()
            .map(|category| category_block(category, library))
            .collect();
        format!(
            "<section class=\"page\">{head}<div class=\"columns\">{}</div></section>\n",
            blocks.concat()
        )
    };
    let mut body = section(&front, &head.concat());
    if !back.is_empty() {
        body.push_str(&section(&back, ""));
    }
    format!(
        "<!doctype html>\n<html lang=\"en\"><head><meta charset=\"utf-8\"><title>{}</title>\
         <style>{STYLE}</style></head><body>\n{body}</body></html>\n",
        escape(&list.name)
    )
}

/// The categories of the front and of the back: the front takes them while their lines fit,
/// and the back takes the rest.
fn pages(categories: &[Category]) -> (Vec<&Category>, Vec<&Category>) {
    let mut used = HEAD_LINES;
    let mut front = Vec::new();
    let mut back = Vec::new();
    for category in categories {
        // The heading, the rows and the space after the category.
        let lines = category.rows.len() + 2;
        if back.is_empty() && used + lines <= PAGE_LINES {
            used += lines;
            front.push(category);
        } else {
            back.push(category);
        }
    }
    (front, back)
}

/// One category: its name and its weight, then one row per item with a box to tick, the
/// quantity, the name, the marks of a worn or consumable item and the weight of the row.
fn category_block(category: &Category, library: &Library) -> String {
    let weight = Totals::of_category(category, library).total.value();
    let rows: Vec<String> = category
        .rows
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
