//! The shared types of glisr: the closet, the lists and the weights, the places with their
//! forecasts in `weather`, the adventures with their tracks in `route`, and their trips by
//! public transport in `trip`. `area` holds the protected areas and `poi` the points of
//! interest along a track. The types hold plain data. The store fills the `Library` and the
//! TUI reads it.

mod area;
mod poi;
mod route;
mod trip;
mod weather;

use std::fmt;
use std::iter::Sum;
use std::ops::Mul;

pub(crate) use area::{AreaClass, AreaSection, AreaSource};
pub(crate) use poi::{Poi, PoiCategory};
pub(crate) use route::{
    Adventure, AdventureId, AdventureMerge, AdventureTarget, Coordinate, KeepPlanned, MapLayer,
    NoteKind, Stats, Status, Track, TrackDraft, TrackKind, TrackSource,
};
pub(crate) use trip::{Direction, Itinerary, Leg, TransitStop, Trip, TripDraft};
pub(crate) use weather::{
    Current, Day, Dropped, Fetched, Forecast, Hour, Place, PlaceId, with_region,
};

/// The id of an item in the closet, as SQLite gives it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct ItemId(pub(crate) i64);

/// The id of a list, as SQLite gives it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct ListId(pub(crate) i64);

/// The id of a category of a list, as SQLite gives it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct CategoryId(pub(crate) i64);

/// The id of a row of a list, as SQLite gives it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct RowId(pub(crate) i64);

/// The id of a category of the closet, as SQLite gives it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct ClosetCategoryId(pub(crate) i64);

/// The id of a link of a list or of an adventure, as SQLite gives it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct LinkId(pub(crate) i64);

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

    /// Multiplies a weight by a quantity and saturates when the product does not fit.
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

/// The seven flags of a row. Only `worn`, `consumable` and `partner` change the totals.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the seven flags mirror the seven columns of a row"
)]
pub(crate) struct Flags {
    pub(crate) worn: bool,
    pub(crate) consumable: bool,
    pub(crate) partner: bool,
    pub(crate) undecided: bool,
    pub(crate) reweigh: bool,
    pub(crate) luxury: bool,
    pub(crate) review: bool,
}

/// One of the seven flags of a row, for the key that toggles it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Flag {
    Worn,
    Consumable,
    Partner,
    Undecided,
    Reweigh,
    Luxury,
    Review,
}

impl Flags {
    /// Gives the flags with `flag` turned over and the other six as they are.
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
    pub(crate) kind: ListKind,
    pub(crate) position: u32,
    pub(crate) categories: Vec<Category>,
    /// The pages of other services for the trip, for example a route planner, in their order.
    pub(crate) links: Vec<Link>,
}

/// A link of a list or of an adventure to the page of another service. An empty label shows the host of the URL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Link {
    pub(crate) id: LinkId,
    pub(crate) label: String,
    pub(crate) url: String,
    pub(crate) position: u32,
}

impl Link {
    /// The label, or the host of the URL without `www.` for a link without a label.
    pub(crate) fn shown_label(&self) -> &str {
        if self.label.is_empty() {
            host(&self.url)
        } else {
            &self.label
        }
    }
}

/// The host of `url`: the text after `://` up to the first `/`, `?` or `#`, without `www.`. A
/// text without `://` is its own host.
pub(crate) fn host(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let host = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    host.strip_prefix("www.").unwrap_or(host)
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
}

impl ListKind {
    /// Every kind in the order of the picker: the seasons first, then the uses.
    pub(crate) const ALL: [Self; 11] = [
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
    pub(crate) list: ListId,
    pub(crate) rows: usize,
    pub(crate) categories: usize,
    pub(crate) new_items: usize,
    pub(crate) linked: usize,
}

/// The whole database in memory. The store fills it and changes it after each write.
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

    /// Finds a list by id, for the screen that opens a list.
    pub(crate) fn list(&self, id: ListId) -> Option<&List> {
        self.lists.iter().find(|list| list.id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: i64) -> Item {
        Item {
            id: ItemId(id),
            name: "Tarp".to_owned(),
            description: String::new(),
            weight: Grams::new(217),
            closet_category: ClosetCategoryId(1),
        }
    }

    fn list(id: i64) -> List {
        List {
            id: ListId(id),
            name: "Weekend".to_owned(),
            description: String::new(),
            starred: false,
            kind: ListKind::Gear,
            links: Vec::new(),
            position: 0,
            categories: Vec::new(),
        }
    }

    #[test]
    fn grams_display_uses_grams_only() {
        assert_eq!(Grams::new(0).to_string(), "0 g");
        assert_eq!(Grams::new(10065).to_string(), "10065 g");
    }

    #[test]
    fn grams_new_and_value_round_trip() {
        assert_eq!(Grams::new(754).value(), 754);
        assert_eq!(Grams::default(), Grams::new(0));
    }

    #[test]
    fn grams_multiply_by_quantity() {
        assert_eq!(Grams::new(1000) * 2, Grams::new(2000));
        let none = 0;
        assert_eq!(Grams::new(1000) * none, Grams::new(0));
    }

    #[test]
    fn grams_multiply_saturates() {
        assert_eq!(Grams::new(u32::MAX) * 2, Grams::new(u32::MAX));
    }

    #[test]
    fn toggled_turns_over_one_flag_only() {
        let flags = Flags {
            worn: true,
            ..Flags::default()
        };
        for flag in [
            Flag::Worn,
            Flag::Consumable,
            Flag::Partner,
            Flag::Undecided,
            Flag::Reweigh,
            Flag::Luxury,
            Flag::Review,
        ] {
            let toggled = flags.toggled(flag);
            assert_ne!(toggled, flags, "{flag:?}");
            assert_eq!(toggled.toggled(flag), flags, "{flag:?}");
        }
        assert_eq!(flags.toggled(Flag::Worn), Flags::default());
    }

    #[test]
    fn grams_saturating_add_and_sub() {
        assert_eq!(
            Grams::new(u32::MAX).saturating_add(Grams::new(1)),
            Grams::new(u32::MAX)
        );
        assert_eq!(Grams::new(5).saturating_sub(Grams::new(9)), Grams::new(0));
        assert_eq!(Grams::new(9).saturating_sub(Grams::new(5)), Grams::new(4));
    }

    #[test]
    fn grams_sum_saturates() {
        let small: Grams = [Grams::new(217), Grams::new(754)].into_iter().sum();
        assert_eq!(small, Grams::new(971));
        let huge: Grams = [Grams::new(u32::MAX), Grams::new(10)].into_iter().sum();
        assert_eq!(huge, Grams::new(u32::MAX));
    }

    #[test]
    fn measure_cycles_through_four_values() {
        let mut measure = Measure::default();
        let mut seen = Vec::new();
        for _ in 0..4 {
            seen.push(measure);
            measure = measure.next();
        }
        assert_eq!(
            seen,
            [
                Measure::Total,
                Measure::Base,
                Measure::Worn,
                Measure::Consumable
            ]
        );
        assert_eq!(measure, Measure::Total);
    }

    #[test]
    fn library_finds_item_and_list_by_id() {
        let library = Library {
            closet_categories: Vec::new(),
            items: vec![item(1), item(2)],
            lists: vec![list(7)],
        };
        assert_eq!(library.item(ItemId(2)), Some(&library.items[1]));
        assert_eq!(library.item(ItemId(3)), None);
        assert_eq!(library.list(ListId(7)), Some(&library.lists[0]));
        assert_eq!(library.list(ListId(8)), None);
    }

    #[test]
    fn flags_default_to_all_off() {
        assert_eq!(
            Flags::default(),
            Flags {
                worn: false,
                consumable: false,
                partner: false,
                undecided: false,
                reweigh: false,
                luxury: false,
                review: false,
            }
        );
    }

    #[test]
    fn every_kind_has_a_stable_key_that_finds_it_again() {
        let keys: Vec<&str> = ListKind::ALL.iter().map(|kind| kind.key()).collect();
        assert_eq!(
            keys,
            [
                "spring",
                "summer",
                "autumn",
                "winter",
                "gear",
                "kitchen",
                "repair",
                "first_aid",
                "clothing",
                "bike",
                "hike",
            ]
        );
        for kind in ListKind::ALL {
            assert_eq!(ListKind::from_key(kind.key()), Some(kind));
        }
    }

    #[test]
    fn an_unknown_key_finds_no_kind() {
        assert_eq!(ListKind::from_key("canoe"), None);
        assert_eq!(ListKind::from_key("Gear"), None);
        assert_eq!(ListKind::from_key(""), None);
    }

    #[test]
    fn a_list_is_gear_by_default_and_first_aid_has_a_space_in_its_name() {
        assert_eq!(ListKind::default(), ListKind::Gear);
        assert_eq!(ListKind::FirstAid.name(), "first aid");
        assert_eq!(ListKind::Winter.name(), "winter");
    }

    #[test]
    fn a_link_without_a_label_shows_the_host_of_its_url() {
        let mut link = Link {
            id: LinkId(1),
            label: String::new(),
            url: "https://www.outdooractive.com/en/route/123?share=1".to_owned(),
            position: 0,
        };
        assert_eq!(link.shown_label(), "outdooractive.com");
        "Route".clone_into(&mut link.label);
        assert_eq!(link.shown_label(), "Route");
    }

    #[test]
    fn the_host_stops_at_the_path_the_query_or_the_fragment() {
        assert_eq!(
            host("https://routeplanner.de/planner/#map=9"),
            "routeplanner.de"
        );
        assert_eq!(host("http://example.org?x=1"), "example.org");
        assert_eq!(host("https://example.org#top"), "example.org");
        assert_eq!(host("example.org/path"), "example.org");
        assert_eq!(host(""), "");
    }
}
