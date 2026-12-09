//! The order of the rows inside each category of a list. `zo` cycles it. The order changes only
//! the view and lasts for the run. The store keeps its positions.

use std::{cmp::Reverse, collections::HashMap};

use crate::{
    model::{Item, ItemId, Row},
    tui::gear::app::{App, ContentLine, Pane, Selection},
};

/// The order of the rows inside a category.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum RowOrder {
    /// The positions of the store.
    #[default]
    Stored,
    /// The weight × `qty`, the heaviest first. The name breaks a tie.
    Weight,
    /// The name, alphabetical, without a difference between upper and lower case.
    Name,
}

impl RowOrder {
    /// The order after this one, for `zo`.
    pub(crate) const fn next(self) -> Self {
        match self {
            Self::Stored => Self::Weight,
            Self::Weight => Self::Name,
            Self::Name => Self::Stored,
        }
    }

    /// The name in the status bar. The stored order shows nothing.
    pub(crate) const fn name(self) -> Option<&'static str> {
        match self {
            Self::Stored => None,
            Self::Weight => Some("weight"),
            Self::Name => Some("name"),
        }
    }

    /// Sorts `rows` of one category. The sort is stable, so equal rows keep the stored order.
    pub(crate) fn sort(self, rows: &mut [&Row], items: &HashMap<ItemId, &Item>) {
        let name = |row: &Row| {
            items
                .get(&row.item)
                .map_or_else(String::new, |item| item.name.to_lowercase())
        };
        match self {
            Self::Stored => {}
            Self::Weight => rows.sort_by_cached_key(|row| {
                let weight = items
                    .get(&row.item)
                    .map_or(0, |item| (item.weight * row.qty).value());
                (Reverse(weight), name(row))
            }),
            Self::Name => rows.sort_by_cached_key(|row| name(row)),
        }
    }
}

impl App {
    /// `zo` cycles the order of the rows in a list. The cursor stays on its line. The closet and
    /// the lists table have no rows, so there the key does nothing.
    pub(super) fn next_order(&mut self) {
        if !matches!(self.selection(), Selection::List(_)) {
            return;
        }
        let line = self.content_line();
        self.order = self.order.next();
        if let Some(line) = line {
            self.select_line_of(line);
        }
    }

    /// `true` when the sorted rows block `J`, `K`, `p` or `P`: a put in a list, or a move of a
    /// row. A heading keeps its moves, because the categories keep their order.
    pub(super) fn order_blocks(&self, put: bool) -> bool {
        self.order != RowOrder::Stored
            && self.pane == Pane::Content
            && matches!(self.selection(), Selection::List(_))
            && !self.shows_details()
            && (put || matches!(self.content_line(), Some(ContentLine::Row(..))))
    }
}
