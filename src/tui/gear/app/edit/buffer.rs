//! The buffer of `dd`, `yy`, `p` and `P`. It holds one row and ends with the run.

use crate::{
    model::{CategoryId, ClosetPlace, Flags, List, Row, RowPlace},
    tui::gear::app::{
        App, Command, ContentLine,
        edit::{
            Buffer, Edit,
            moves::{END, position},
            row_place,
        },
    },
};

impl Buffer {
    /// The item, the quantity and the flags of a row.
    const fn of_row(row: &Row) -> Self {
        Self {
            item: row.item,
            qty: row.qty,
            flags: row.flags,
        }
    }
}

impl App {
    /// `dd` on a row: the row goes into the buffer and out of the list.
    pub(super) fn cut_row(&mut self) -> Option<Command> {
        let (_, row) = self.cursor_row()?;
        let (id, buffer) = (row.id, Buffer::of_row(row));
        self.buffer = Some(buffer);
        Some(Command::Edit(Edit::RemoveRow(id)))
    }

    /// `yy` on a row or on a closet item. A row goes in without the mark `packed`. An item goes
    /// in with quantity 1 and no flag.
    pub(super) fn copy_entry(&mut self) -> Option<()> {
        let buffer = match self.content_line()? {
            // A copy starts unpacked, so a template never gets the check of a trip list.
            ContentLine::Row(..) => Buffer {
                flags: Flags {
                    packed: false,
                    ..self.cursor_row()?.1.flags
                },
                ..Buffer::of_row(self.cursor_row()?.1)
            },
            ContentLine::Item(item) => Buffer {
                item,
                qty: 1,
                flags: Flags::default(),
            },
            ContentLine::ClosetCategory(_)
            | ContentLine::Category(_)
            | ContentLine::List(_)
            | ContentLine::Blank
            | ContentLine::Note(_)
            | ContentLine::Links
            | ContentLine::Link(_)
            | ContentLine::Routes
            | ContentLine::Adventure(_) => {
                return None;
            }
        };
        self.buffer = Some(buffer);
        Some(())
    }

    /// `p` puts the buffer after the cursor and `P` before it, into the category of the cursor.
    /// On a heading, `p` puts at the start of that category and `P` at the end of the previous
    /// one. A list without a category gets the category of the closet category of the item.
    pub(super) fn put(&mut self, after: bool) -> Option<Command> {
        let Some(buffer) = self.buffer else {
            "the buffer is empty, dd or yy fills it".clone_into(&mut self.status.text);
            return None;
        };
        let list = self.selected_list()?;
        let (place, at) = match self.content_line() {
            Some(ContentLine::Row(category, row)) => {
                let rows = &self.list_category(category)?.rows;
                let index = rows.iter().position(|other| other.id == row)?;
                let index = if after { index + 1 } else { index };
                (RowPlace::Category(category), position(index)?)
            }
            Some(ContentLine::Category(category)) => heading_place(list, category, after)?,
            _ => {
                let closet = self.library.item(buffer.item)?.closet_category;
                let name = self.closet_place_name(&ClosetPlace::Existing(closet));
                (row_place(list, None, &name), END)
            }
        };
        Some(Command::Edit(Edit::PutRow(place, at, buffer)))
    }
}

/// The place of `p` and `P` on a heading. `P` on the first heading puts at the start of its
/// category, because no category comes before it.
fn heading_place(list: &List, category: CategoryId, after: bool) -> Option<(RowPlace, u32)> {
    let index = list
        .categories
        .iter()
        .position(|other| other.id == category)?;
    let previous = index
        .checked_sub(1)
        .and_then(|before| list.categories.get(before));
    match previous {
        Some(previous) if !after => Some((RowPlace::Category(previous.id), END)),
        _ => Some((RowPlace::Category(category), 0)),
    }
}
