//! The edits of the TUI that write more than one record: a row in a new category, and an item in
//! a new closet category with its row. Each edit is one transaction, so a failed step leaves no
//! new category without its row.

use anyhow::Result;
use rusqlite::Connection;

use super::{
    Store, ensure_exists,
    items::{insert_closet_category, insert_item, write_item},
    lists::insert_category,
    rows::{add_row_on, put_row_on},
};
use crate::model::{
    CategoryId, ClosetCategoryId, ClosetPlace, Flags, Item, ItemDraft, ItemId, RowId, RowPlace,
};

impl Store {
    /// Adds a row of `item` at the end of the category of `place`, and first that category when
    /// it is new. Gives back the category and the row, for the cursor.
    pub(crate) fn add_row_in(&self, place: &RowPlace, item: ItemId) -> Result<(CategoryId, RowId)> {
        self.edit(|connection| {
            let category = category_of(connection, place)?;
            Ok((category, add_row_on(connection, category, item)?))
        })
    }

    /// Puts a row at `position` of the category of `place`, and first that category when it is
    /// new, for `p` and `P` of the buffer.
    pub(crate) fn put_row_in(
        &self,
        place: &RowPlace,
        item: ItemId,
        qty: u32,
        flags: Flags,
        position: u32,
    ) -> Result<(CategoryId, RowId)> {
        self.edit(|connection| {
            let category = category_of(connection, place)?;
            let row = put_row_on(connection, category, item, qty, flags, position)?;
            Ok((category, row))
        })
    }

    /// Adds the item of the form, first its closet category when it is new, then its row when a
    /// list asked for one.
    pub(crate) fn add_item_from(
        &self,
        draft: &ItemDraft,
        place: Option<&RowPlace>,
    ) -> Result<(ItemId, Option<(CategoryId, RowId)>)> {
        self.edit(|connection| {
            let closet_category = closet_category_of(connection, &draft.closet_category)?;
            let item = insert_item(
                connection,
                &draft.name,
                &draft.description,
                draft.weight,
                closet_category,
            )?;
            let row = place
                .map(|place| {
                    let category = category_of(connection, place)?;
                    Ok::<_, anyhow::Error>((category, add_row_on(connection, category, item)?))
                })
                .transpose()?;
            Ok((item, row))
        })
    }

    /// Writes every field of the form into the item, first its closet category when it is new.
    pub(crate) fn update_item_from(&self, id: ItemId, draft: &ItemDraft) -> Result<()> {
        self.edit(|connection| {
            let closet_category = closet_category_of(connection, &draft.closet_category)?;
            write_item(
                connection,
                &Item {
                    id,
                    name: draft.name.clone(),
                    description: draft.description.clone(),
                    weight: draft.weight,
                    closet_category,
                },
            )
        })
    }
}

/// The category of `place`. A new category goes in at the end of its list.
fn category_of(connection: &Connection, place: &RowPlace) -> Result<CategoryId> {
    match place {
        RowPlace::Category(id) => Ok(*id),
        RowPlace::NewCategory(list, name) => {
            ensure_exists(connection, "lists", list.0, "list")?;
            insert_category(connection, *list, name)
        }
    }
}

/// The closet category of `place`. A new closet category goes in at the end.
fn closet_category_of(connection: &Connection, place: &ClosetPlace) -> Result<ClosetCategoryId> {
    match place {
        ClosetPlace::Existing(id) => Ok(*id),
        ClosetPlace::New(name) => insert_closet_category(connection, name),
    }
}
