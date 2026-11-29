//! The read side of the store. `load` reads the whole database into a `Library`.

use std::collections::HashMap;

use anyhow::Result;
use rusqlite::Connection;

use super::Store;
use crate::model::{
    Category, CategoryId, ClosetCategory, ClosetCategoryId, Flags, Grams, Item, ItemId, Library,
    Link, LinkId, List, ListId, ListKind, Row, RowId,
};

impl Store {
    /// Reads the whole database in one read transaction, so the `Library` is one consistent
    /// snapshot.
    pub(crate) fn load(&self) -> Result<Library> {
        let mut connection = self.connect()?;
        let transaction = connection.transaction()?;
        Ok(Library {
            closet_categories: read_closet_categories(&transaction)?,
            items: read_items(&transaction)?,
            lists: read_lists(&transaction)?,
        })
    }
}

/// Reads the closet categories in their order.
fn read_closet_categories(connection: &Connection) -> Result<Vec<ClosetCategory>> {
    let mut statement = connection
        .prepare("SELECT id, name, position FROM closet_categories ORDER BY position, id")?;
    let categories = statement
        .query_map([], |row| {
            Ok(ClosetCategory {
                id: ClosetCategoryId(row.get(0)?),
                name: row.get(1)?,
                position: row.get(2)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(categories)
}

/// Reads the items in the order of the closet: by closet category, then by position.
fn read_items(connection: &Connection) -> Result<Vec<Item>> {
    let mut statement = connection.prepare(
        "SELECT items.id, items.name, items.description, items.weight_g, items.closet_category_id
         FROM items JOIN closet_categories ON closet_categories.id = items.closet_category_id
         ORDER BY closet_categories.position, items.position, items.id",
    )?;
    let items = statement
        .query_map([], |row| {
            Ok(Item {
                id: ItemId(row.get(0)?),
                name: row.get(1)?,
                description: row.get(2)?,
                weight: Grams::new(row.get(3)?),
                closet_category: ClosetCategoryId(row.get(4)?),
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(items)
}

/// Reads the rows of every category, grouped by the id of their category.
fn read_rows(connection: &Connection) -> Result<HashMap<i64, Vec<Row>>> {
    let mut statement = connection.prepare(
        "SELECT category_id, id, item_id, position, qty, worn, consumable, partner, undecided,
                reweigh, luxury, review, packed
         FROM rows ORDER BY position, id",
    )?;
    let mut grouped: HashMap<i64, Vec<Row>> = HashMap::new();
    let mut cursor = statement.query([])?;
    while let Some(row) = cursor.next()? {
        grouped.entry(row.get(0)?).or_default().push(Row {
            id: RowId(row.get(1)?),
            item: ItemId(row.get(2)?),
            position: row.get(3)?,
            qty: row.get(4)?,
            flags: Flags {
                worn: row.get(5)?,
                consumable: row.get(6)?,
                partner: row.get(7)?,
                undecided: row.get(8)?,
                reweigh: row.get(9)?,
                luxury: row.get(10)?,
                review: row.get(11)?,
                packed: row.get(12)?,
            },
        });
    }
    Ok(grouped)
}

/// Reads the categories of every list with their rows, grouped by the id of their list.
fn read_categories(connection: &Connection) -> Result<HashMap<i64, Vec<Category>>> {
    let mut rows = read_rows(connection)?;
    let mut statement = connection
        .prepare("SELECT list_id, id, name, position FROM categories ORDER BY position, id")?;
    let mut grouped: HashMap<i64, Vec<Category>> = HashMap::new();
    let mut cursor = statement.query([])?;
    while let Some(row) = cursor.next()? {
        let id: i64 = row.get(1)?;
        grouped.entry(row.get(0)?).or_default().push(Category {
            id: CategoryId(id),
            name: row.get(2)?,
            position: row.get(3)?,
            rows: rows.remove(&id).unwrap_or_default(),
        });
    }
    Ok(grouped)
}

/// The links of the lists and of the adventures: the table and the column of the owner.
#[derive(Debug, Clone, Copy)]
pub(super) enum Links {
    Lists,
    Adventures,
}

/// Reads the links of every list or adventure, grouped by the id of their owner.
pub(super) fn read_links(connection: &Connection, links: Links) -> Result<HashMap<i64, Vec<Link>>> {
    let sql = match links {
        Links::Lists => {
            "SELECT list_id, id, label, url, position FROM list_links ORDER BY position, id"
        }
        Links::Adventures => {
            "SELECT adventure_id, id, label, url, position FROM adventure_links
             ORDER BY position, id"
        }
    };
    let mut statement = connection.prepare(sql)?;
    let mut grouped: HashMap<i64, Vec<Link>> = HashMap::new();
    let mut cursor = statement.query([])?;
    while let Some(row) = cursor.next()? {
        grouped.entry(row.get(0)?).or_default().push(Link {
            id: LinkId(row.get(1)?),
            label: row.get(2)?,
            url: row.get(3)?,
            position: row.get(4)?,
        });
    }
    Ok(grouped)
}

/// Reads the lists in their order with all their categories, rows and links.
fn read_lists(connection: &Connection) -> Result<Vec<List>> {
    let mut categories = read_categories(connection)?;
    let mut links = read_links(connection, Links::Lists)?;
    let mut statement = connection.prepare(
        "SELECT id, name, description, starred, position, kind, template FROM lists
         ORDER BY position, id",
    )?;
    let mut lists = Vec::new();
    let mut cursor = statement.query([])?;
    while let Some(row) = cursor.next()? {
        let id: i64 = row.get(0)?;
        lists.push(List {
            id: ListId(id),
            name: row.get(1)?,
            description: row.get(2)?,
            starred: row.get(3)?,
            template: row.get(6)?,
            kind: kind(id, &row.get::<_, String>(5)?),
            position: row.get(4)?,
            categories: categories.remove(&id).unwrap_or_default(),
            links: links.remove(&id).unwrap_or_default(),
        });
    }
    Ok(lists)
}

/// The kind of the list `id` for its store key. An unknown key, from a newer release or a hand
/// edit, loads as `gear` and writes a warning to the log.
fn kind(id: i64, key: &str) -> ListKind {
    ListKind::from_key(key).unwrap_or_else(|| {
        tracing::warn!(list = id, key, "unknown list kind, shown as gear");
        ListKind::Gear
    })
}
