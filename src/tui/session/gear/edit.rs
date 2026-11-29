//! Writes one edit of the app through the store and tells the app where the cursor goes.

use anyhow::Result;

use crate::{
    model::{ItemDraft, ItemId, RowPlace},
    store::Store,
    tui::gear::app::{Buffer, ContentLine, Edit, Target},
};

/// The row goes to the end of its new category.
const END: u32 = u32::MAX;

/// Runs `edit`. Each edit is one store method and one transaction, so a failed edit changes
/// nothing. A new category or closet category goes in with its row or item.
pub(super) fn run(store: &Store, edit: &Edit) -> Result<Target> {
    let line = |line: ContentLine| Ok(Target::Line(line));
    match edit {
        Edit::AddList(name) => store.add_list(name).map(Target::List),
        Edit::RenameList(id, name) => store.rename_list(*id, name).map(|()| Target::List(*id)),
        Edit::DescribeList(id, text) => store.describe_list(*id, text).map(|()| Target::List(*id)),
        Edit::StarList(id, starred) => store.star_list(*id, *starred).map(|()| Target::List(*id)),
        Edit::SetTemplate(id, template) => store
            .set_template(*id, *template)
            .map(|()| Target::List(*id)),
        Edit::SetListKind(id, kind) => store.set_list_kind(*id, *kind).map(|()| Target::List(*id)),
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
        Edit::PackRow(row, flags, next) => {
            store.set_flags(*row, *flags)?;
            line(*next)
        }
        Edit::UnpackList(list) => store.unpack_list(*list).map(|()| Target::Stay),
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
        Edit::ReorderList(id, position) => {
            store.reorder_list(*id, *position)?;
            Ok(Target::List(*id))
        }
        Edit::ReorderCategory(id, position) => {
            store.reorder_category(*id, *position)?;
            line(ContentLine::Category(*id))
        }
        Edit::PlaceRow(row, category, position) => {
            store.move_row_to_category(*row, *category, *position)?;
            line(ContentLine::Row(*category, *row))
        }
        Edit::ReorderClosetCategory(id, position) => {
            store.reorder_closet_category(*id, *position)?;
            line(ContentLine::ClosetCategory(*id))
        }
        Edit::ReorderItem(id, position) => {
            store.reorder_item(*id, *position)?;
            line(ContentLine::Item(*id))
        }
        Edit::PutRow(place, position, buffer) => put_row(store, place, *position, *buffer),
        Edit::AddLink(list, draft) => line(ContentLine::Link(store.add_link(
            *list,
            &draft.label,
            &draft.url,
        )?)),
        Edit::UpdateLink(id, draft) => {
            store.update_link(*id, &draft.label, &draft.url)?;
            line(ContentLine::Link(*id))
        }
        Edit::ReorderLink(id, position) => {
            store.reorder_link(*id, *position)?;
            line(ContentLine::Link(*id))
        }
        Edit::RemoveLink(id) => store.remove_link(*id).map(|()| Target::Stay),
    }
}

/// Adds the row, and first its category when the list has none with the name.
fn add_row(store: &Store, place: &RowPlace, item: ItemId) -> Result<Target> {
    let (category, row) = store.add_row_in(place, item)?;
    Ok(Target::Line(ContentLine::Row(category, row)))
}

/// Puts the row of the buffer at `position`, and first its category when the list has none
/// with the name.
fn put_row(store: &Store, place: &RowPlace, position: u32, buffer: Buffer) -> Result<Target> {
    let (category, row) =
        store.put_row_in(place, buffer.item, buffer.qty, buffer.flags, position)?;
    Ok(Target::Line(ContentLine::Row(category, row)))
}

/// Adds the item with its new closet category and its row. The cursor goes to the row in a list
/// and to the item in the closet.
fn add_item(store: &Store, draft: &ItemDraft, place: Option<&RowPlace>) -> Result<Target> {
    let line = match store.add_item_from(draft, place)? {
        (_, Some((category, row))) => ContentLine::Row(category, row),
        (item, None) => ContentLine::Item(item),
    };
    Ok(Target::Line(line))
}

/// Writes every field of the form into the item.
fn update_item(store: &Store, id: ItemId, draft: &ItemDraft) -> Result<Target> {
    store.update_item_from(id, draft)?;
    Ok(Target::Line(ContentLine::Item(id)))
}
