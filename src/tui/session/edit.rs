//! Writes one edit of the app through the store and tells the app where the cursor goes.

use anyhow::Result;

use crate::{
    model::{ClosetCategoryId, Item, ItemId},
    store::Store,
    tui::app::{ClosetPlace, ContentLine, Edit, ItemDraft, RowPlace, Target},
};

/// The row goes to the end of its new category.
const END: u32 = u32::MAX;

/// Runs `edit`. Each store method is one transaction, so a failed method changes nothing. An
/// edit that adds a category or a closet category first runs two or three methods.
pub(super) fn run(store: &Store, edit: &Edit) -> Result<Target> {
    let line = |line: ContentLine| Ok(Target::Line(line));
    match edit {
        Edit::AddList(name) => store.add_list(name).map(Target::List),
        Edit::RenameList(id, name) => store.rename_list(*id, name).map(|()| Target::List(*id)),
        Edit::DescribeList(id, text) => store.describe_list(*id, text).map(|()| Target::List(*id)),
        Edit::StarList(id, starred) => store.star_list(*id, *starred).map(|()| Target::List(*id)),
        Edit::RemoveList(id) => store.remove_list(*id).map(|()| Target::Stay),
        Edit::AddCategory(list, name) => {
            line(ContentLine::Category(store.add_category(*list, name)?))
        }
        Edit::RenameCategory(id, name) => {
            store.rename_category(*id, name)?;
            line(ContentLine::Category(*id))
        }
        Edit::RemoveCategory(id) => store.remove_category(*id).map(|()| Target::Stay),
        Edit::AddRow(place, item) => add_row(store, place, *item),
        Edit::SetQty(category, row, qty) => {
            store.set_qty(*row, *qty)?;
            line(ContentLine::Row(*category, *row))
        }
        Edit::SetFlags(category, row, flags) => {
            store.set_flags(*row, *flags)?;
            line(ContentLine::Row(*category, *row))
        }
        Edit::MoveRow(row, category) => {
            store.move_row_to_category(*row, *category, END)?;
            line(ContentLine::Row(*category, *row))
        }
        Edit::RemoveRow(row) => store.remove_row(*row).map(|()| Target::Stay),
        Edit::AddClosetCategory(name) => line(ContentLine::ClosetCategory(
            store.add_closet_category(name)?,
        )),
        Edit::RenameClosetCategory(id, name) => {
            store.rename_closet_category(*id, name)?;
            line(ContentLine::ClosetCategory(*id))
        }
        Edit::RemoveClosetCategory(id) => store.remove_closet_category(*id).map(|()| Target::Stay),
        Edit::MergeClosetCategory(from, into) => {
            store.merge_closet_category(*from, *into)?;
            line(ContentLine::ClosetCategory(*into))
        }
        Edit::AddItem(draft, place) => add_item(store, draft, place.as_ref()),
        Edit::UpdateItem(id, draft) => update_item(store, *id, draft),
        Edit::MoveItem(id, category) => {
            store.move_item(*id, *category)?;
            line(ContentLine::Item(*id))
        }
        Edit::MergeItem(from, into) => {
            store.merge_item(*from, *into)?;
            line(ContentLine::Item(*into))
        }
        Edit::RemoveItem(id) => store.remove_item(*id).map(|()| Target::Stay),
    }
}

/// Adds the row, and first its category when the list has none with the name.
fn add_row(store: &Store, place: &RowPlace, item: ItemId) -> Result<Target> {
    let category = match place {
        RowPlace::Category(id) => *id,
        RowPlace::NewCategory(list, name) => store.add_category(*list, name)?,
    };
    let row = store.add_row(category, item)?;
    Ok(Target::Line(ContentLine::Row(category, row)))
}

/// Adds the item, first its closet category when it is new, then its row when a list asked
/// for one. The cursor goes to the row in a list and to the item in the closet.
fn add_item(store: &Store, draft: &ItemDraft, place: Option<&RowPlace>) -> Result<Target> {
    let closet_category = closet_category(store, &draft.closet_category)?;
    let item = store.add_item(
        &draft.name,
        &draft.description,
        draft.weight,
        closet_category,
    )?;
    match place {
        Some(place) => add_row(store, place, item),
        None => Ok(Target::Line(ContentLine::Item(item))),
    }
}

/// Writes every field of the form into the item.
fn update_item(store: &Store, id: ItemId, draft: &ItemDraft) -> Result<Target> {
    let closet_category = closet_category(store, &draft.closet_category)?;
    store.update_item(&Item {
        id,
        name: draft.name.clone(),
        description: draft.description.clone(),
        weight: draft.weight,
        closet_category,
    })?;
    Ok(Target::Line(ContentLine::Item(id)))
}

/// The id of the closet category of the form. A new one goes to the store first.
fn closet_category(store: &Store, place: &ClosetPlace) -> Result<ClosetCategoryId> {
    match place {
        ClosetPlace::Existing(id) => Ok(*id),
        ClosetPlace::New(name) => store.add_closet_category(name),
    }
}
