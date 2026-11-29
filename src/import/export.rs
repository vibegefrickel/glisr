//! The export of a list as a lighterpack CSV, and the `glisr list` summary.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use crate::model::Totals;
use crate::model::{Library, List};

/// The columns of a lighterpack export, in their order.
const HEADER: [&str; 10] = [
    "Item Name",
    "Category",
    "desc",
    "qty",
    "weight",
    "unit",
    "url",
    "price",
    "worn",
    "consumable",
];

/// Writes a list as CSV text. The flags that lighterpack does not know stay out.
pub(crate) fn csv_text(list: &List, library: &Library) -> Result<String> {
    let mut writer = ::csv::Writer::from_writer(Vec::new());
    writer.write_record(HEADER)?;
    for category in &list.categories {
        for row in &category.rows {
            let item = library
                .item(row.item)
                .with_context(|| format!("row {} points to a missing item", row.id.0))?;
            writer.write_record([
                item.name.as_str(),
                category.name.as_str(),
                item.description.as_str(),
                &row.qty.to_string(),
                &item.weight.value().to_string(),
                "gram",
                "",
                "0",
                if row.flags.worn { "Worn" } else { "" },
                if row.flags.consumable {
                    "Consumable"
                } else {
                    ""
                },
            ])?;
        }
    }
    let bytes = writer.into_inner().context("finish the CSV")?;
    String::from_utf8(bytes).context("the CSV is not UTF-8")
}

/// Finds a list by name without regard to case, or by id. Two lists with one name are an error
/// that names both ids.
pub(crate) fn find_list<'a>(library: &'a Library, query: &str) -> Result<&'a List> {
    let query = query.trim();
    let named: Vec<&List> = library
        .lists
        .iter()
        .filter(|list| list.name.trim().to_lowercase() == query.to_lowercase())
        .collect();
    match named.as_slice() {
        [list] => return Ok(list),
        [] => {}
        several => {
            let ids: Vec<String> = several.iter().map(|list| list.id.0.to_string()).collect();
            anyhow::bail!(
                "{} lists are named \"{query}\", use an id: {}",
                several.len(),
                ids.join(", ")
            );
        }
    }
    query
        .parse::<i64>()
        .ok()
        .and_then(|id| library.lists.iter().find(|list| list.id.0 == id))
        .with_context(|| format!("no list \"{query}\""))
}

/// Gives the file name of a list: the name with `/` and control characters as `_`.
pub(crate) fn file_name(name: &str) -> String {
    let safe: String = name
        .chars()
        .map(|character| {
            if character == '/' || character.is_control() {
                '_'
            } else {
                character
            }
        })
        .collect();
    format!("{safe}.csv")
}

/// Writes one file per list into the directory and gives back the paths. A file that exists
/// is written over. When two lists give the same file name, the later file name gets the id
/// of its list, and a counter if that name is taken too, because the volume of macOS ignores the
/// case and a backup must not lose a list.
pub(crate) fn write_all(library: &Library, directory: &Path) -> Result<Vec<PathBuf>> {
    std::fs::create_dir_all(directory)
        .with_context(|| format!("cannot create {}", directory.display()))?;
    let mut taken = HashSet::new();
    let mut paths = Vec::new();
    for list in &library.lists {
        let mut name = file_name(&list.name);
        let mut counter = 1;
        while !taken.insert(name.to_lowercase()) {
            let suffix = if counter == 1 {
                list.id.0.to_string()
            } else {
                format!("{}-{counter}", list.id.0)
            };
            name = file_name(&format!("{} ({suffix})", list.name));
            counter += 1;
        }
        let path = directory.join(name);
        write_file(&path, &csv_text(list, library)?)?;
        paths.push(path);
    }
    Ok(paths)
}

/// Writes a text to a file in one step, so a crash never leaves half a file.
pub(crate) fn write_file(path: &Path, text: &str) -> Result<()> {
    tuilibr::files::write_atomic(path, text.as_bytes(), None)
        .with_context(|| format!("cannot write {}", path.display()))
}

/// Gives the lines of `glisr list`: the starred lists first, then the position order.
pub(crate) fn list_lines(library: &Library) -> Vec<String> {
    let mut lists: Vec<&List> = library.lists.iter().collect();
    lists.sort_by_key(|list| (!list.starred, list.position, list.id.0));
    lists
        .into_iter()
        .map(|list| {
            let totals = Totals::of_list(list, library);
            format!(
                "{} {}  {} rows  {} total  {} base",
                if list.starred { '*' } else { ' ' },
                list.name,
                totals.rows,
                totals.total,
                totals.base,
            )
        })
        .collect()
}
