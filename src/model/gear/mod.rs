//! The closet, the lists, the weights and the edit targets of the Gear tab.

#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::fmt;
use std::iter::Sum;
use std::ops::Mul;

use super::{CategoryId, ClosetCategoryId, ItemId, Link, ListId, RowId};

/// A weight in grams. glisr shows grams only, so the type has no other unit.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct Grams(u32);

impl Grams {
    /// Makes a weight in a `const` context, for tables and tests.
    pub(crate) const fn new(grams: u32) -> Self {
        Self(grams)
    }

    /// Gives the plain number, for the chart and the store.
    pub(crate) const fn value(self) -> u32 {
        self.0
    }

    /// Adds two weights so that a huge list stops at the maximum and never wraps.
    pub(crate) const fn saturating_add(self, other: Self) -> Self {
        Self(self.0.saturating_add(other.0))
    }

    /// Subtracts a weight so that the result never goes below 0 g.
    pub(crate) const fn saturating_sub(self, other: Self) -> Self {
        Self(self.0.saturating_sub(other.0))
    }
}

impl fmt::Display for Grams {
    /// Writes grams only, never kilograms, as lighterpack shows them.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} g", self.0)
    }
}

impl Mul<u32> for Grams {
    type Output = Self;

    /// Multiplies a weight by a quantity. A product that does not fit saturates.
    fn mul(self, rhs: u32) -> Self {
        Self(self.0.saturating_mul(rhs))
    }
}

impl Sum for Grams {
    /// Sums weights with saturation, so `Iterator::sum` never panics.
    fn sum<I: Iterator<Item = Self>>(iter: I) -> Self {
        iter.fold(Self::default(), Self::saturating_add)
    }
}

/// A category of the closet. An item has exactly one of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ClosetCategory {
    pub(crate) id: ClosetCategoryId,
    pub(crate) name: String,
    pub(crate) position: u32,
}

/// A piece of gear in the closet. A row of a list points to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Item {
    pub(crate) id: ItemId,
    pub(crate) name: String,
    pub(crate) description: String,
    pub(crate) weight: Grams,
    pub(crate) closet_category: ClosetCategoryId,
}

/// The seven flags of a row and the mark `packed`. Only `worn`, `consumable` and `partner`
/// change the totals.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the flags mirror the flag columns of a row"
)]
pub(crate) struct Flags {
    pub(crate) worn: bool,
    pub(crate) consumable: bool,
    pub(crate) partner: bool,
    pub(crate) undecided: bool,
    pub(crate) reweigh: bool,
    pub(crate) luxury: bool,
    pub(crate) review: bool,
    pub(crate) packed: bool,
}

/// One of the flags of a row, for the key that toggles it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Flag {
    Worn,
    Consumable,
    Partner,
    Undecided,
    Reweigh,
    Luxury,
    Review,
    Packed,
}

impl Flags {
    /// Gives the flags with `flag` turned over and the others as they are.
    pub(crate) const fn toggled(self, flag: Flag) -> Self {
        let mut flags = self;
        match flag {
            Flag::Worn => flags.worn = !flags.worn,
            Flag::Consumable => flags.consumable = !flags.consumable,
            Flag::Partner => flags.partner = !flags.partner,
            Flag::Undecided => flags.undecided = !flags.undecided,
            Flag::Reweigh => flags.reweigh = !flags.reweigh,
            Flag::Luxury => flags.luxury = !flags.luxury,
            Flag::Review => flags.review = !flags.review,
            Flag::Packed => flags.packed = !flags.packed,
        }
        flags
    }
}

/// One item in one list, with a quantity and the flags. The row holds the id, not the item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Row {
    pub(crate) id: RowId,
    pub(crate) item: ItemId,
    pub(crate) position: u32,
    pub(crate) qty: u32,
    pub(crate) flags: Flags,
}

/// A group of rows in a list. It has a name and an order, but no link to a closet category.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Category {
    pub(crate) id: CategoryId,
    pub(crate) name: String,
    pub(crate) position: u32,
    pub(crate) rows: Vec<Row>,
}

/// A packing list with its categories.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct List {
    pub(crate) id: ListId,
    pub(crate) name: String,
    pub(crate) description: String,
    pub(crate) starred: bool,
    /// A template is a generic list that the Packing list box of the Routes tab copies for a trip.
    pub(crate) template: bool,
    pub(crate) kind: ListKind,
    pub(crate) position: u32,
    pub(crate) categories: Vec<Category>,
    /// The pages of other services for the trip, for example a route planner, in their order.
    pub(crate) links: Vec<Link>,
}

/// The kind of a list. It gives the list its icon. The store keeps the text key.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub(crate) enum ListKind {
    Spring,
    Summer,
    Autumn,
    Winter,
    #[default]
    Gear,
    Kitchen,
    Repair,
    FirstAid,
    Clothing,
    Bike,
    Hike,
    Fastpack,
}

impl ListKind {
    /// Every kind in the order of the picker: the seasons first, then the uses.
    pub(crate) const ALL: [Self; 12] = [
        Self::Spring,
        Self::Summer,
        Self::Autumn,
        Self::Winter,
        Self::Gear,
        Self::Kitchen,
        Self::Repair,
        Self::FirstAid,
        Self::Clothing,
        Self::Bike,
        Self::Hike,
        Self::Fastpack,
    ];

    /// Gives the stable key of the store. A key never changes, because old files keep it.
    pub(crate) const fn key(self) -> &'static str {
        match self {
            Self::Spring => "spring",
            Self::Summer => "summer",
            Self::Autumn => "autumn",
            Self::Winter => "winter",
            Self::Gear => "gear",
            Self::Kitchen => "kitchen",
            Self::Repair => "repair",
            Self::FirstAid => "first_aid",
            Self::Clothing => "clothing",
            Self::Bike => "bike",
            Self::Hike => "hike",
            Self::Fastpack => "fastpack",
        }
    }

    /// Finds the kind of a store key, so the load can see an unknown key.
    pub(crate) fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.key() == key)
    }

    /// Gives the name that the picker and the header show.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::FirstAid => "first aid",
            other => other.key(),
        }
    }
}

/// The weight sums of a list or of a category. The module `totals` computes them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Totals {
    pub(crate) total: Grams,
    pub(crate) pack: Grams,
    pub(crate) base: Grams,
    pub(crate) worn: Grams,
    pub(crate) consumable: Grams,
    /// The number of rows with a known item, with partner rows and rows with qty 0 included.
    pub(crate) rows: usize,
    /// The sum of the quantities of the rows that count, without partner rows and rows with qty 0.
    pub(crate) items: u64,
}

/// The category that takes a new row. The store adds a new category in the transaction of the
/// row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum RowPlace {
    Category(CategoryId),
    /// The list has no category with the name, so the store adds it at the end.
    NewCategory(ListId, String),
}

/// The closet category of the item form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ClosetPlace {
    Existing(ClosetCategoryId),
    /// The store adds the closet category in the transaction of the item.
    New(String),
}

/// The fields of the item form after the check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ItemDraft {
    pub(crate) name: String,
    pub(crate) description: String,
    pub(crate) weight: Grams,
    pub(crate) closet_category: ClosetPlace,
}

/// The weight that the chart shows. The key `t` cycles through the four values.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Measure {
    #[default]
    Total,
    Base,
    Worn,
    Consumable,
}

impl Measure {
    /// Gives the next measure of the cycle, so the key `t` needs no state.
    pub(crate) const fn next(self) -> Self {
        match self {
            Self::Total => Self::Base,
            Self::Base => Self::Worn,
            Self::Worn => Self::Consumable,
            Self::Consumable => Self::Total,
        }
    }
}

/// One row of an imported file, before the import matches it to the closet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ImportRow {
    pub(crate) name: String,
    pub(crate) category: String,
    pub(crate) description: String,
    pub(crate) qty: u32,
    pub(crate) weight: Grams,
    pub(crate) worn: bool,
    pub(crate) consumable: bool,
}

/// What one import did, for the report on stdout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ImportReport {
    pub(crate) rows: usize,
    pub(crate) categories: usize,
    pub(crate) new_items: usize,
    pub(crate) linked: usize,
}

/// The whole database in memory. The session loads it again after each edit.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Library {
    pub(crate) closet_categories: Vec<ClosetCategory>,
    pub(crate) items: Vec<Item>,
    pub(crate) lists: Vec<List>,
}

impl Library {
    /// Finds an item by id, because a row holds only the id.
    pub(crate) fn item(&self, id: ItemId) -> Option<&Item> {
        self.items.iter().find(|item| item.id == id)
    }

    /// The items by their ids, for a draw or a sort that looks up an item per line: `item`
    /// searches the list, so a closet of 500 items costs 500 steps per line.
    pub(crate) fn item_index(&self) -> HashMap<ItemId, &Item> {
        self.items.iter().map(|item| (item.id, item)).collect()
    }

    /// Finds a list by id, for the screen that opens a list.
    pub(crate) fn list(&self, id: ListId) -> Option<&List> {
        self.lists.iter().find(|list| list.id == id)
    }
}
