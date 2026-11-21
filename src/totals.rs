//! The weight totals of a list and of a category. The rules copy lighterpack, plus the flag
//! `partner`. The module is pure: it reads a `Library` and changes nothing.

use crate::model::{Category, Grams, Library, List, Measure, Row, Totals};

impl Totals {
    /// Sums all categories of a list. `base` clamps at 0 g for the whole list, so it can differ
    /// from the sum of the category bases.
    pub(crate) fn of_list(list: &List, library: &Library) -> Self {
        Self::of_rows(
            list.categories.iter().flat_map(|category| &category.rows),
            library,
        )
    }

    /// Sums the rows of one category, for the subtotal and the chart bar.
    pub(crate) fn of_category(category: &Category, library: &Library) -> Self {
        Self::of_rows(&category.rows, library)
    }

    /// Gives the sum that the chart shows for a measure.
    pub(crate) const fn measure(&self, measure: Measure) -> Grams {
        match measure {
            Measure::Total => self.total,
            Measure::Base => self.base,
            Measure::Worn => self.worn,
            Measure::Consumable => self.consumable,
        }
    }

    /// Applies the rules of the plan to a row sequence, in one place for lists and categories.
    fn of_rows<'a>(rows: impl IntoIterator<Item = &'a Row>, library: &Library) -> Self {
        let mut totals = Self::default();
        for row in rows {
            let Some(item) = library.item(row.item) else {
                continue;
            };
            totals.rows += 1;
            if row.flags.partner || row.qty == 0 {
                continue;
            }
            let weight = item.weight;
            let line = weight * row.qty;
            totals.items += u64::from(row.qty);
            totals.total = totals.total.saturating_add(line);
            if row.flags.consumable {
                totals.consumable = totals.consumable.saturating_add(line);
            }
            if row.flags.worn {
                totals.worn = totals.worn.saturating_add(weight);
            }
        }
        totals.pack = totals.total.saturating_sub(totals.worn);
        totals.base = totals.pack.saturating_sub(totals.consumable);
        totals
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{
        CategoryId, ClosetCategoryId, Flags, Item, ItemId, ListId, ListKind, RowId,
    };

    const WORN: Flags = Flags {
        worn: true,
        consumable: false,
        partner: false,
        undecided: false,
        reweigh: false,
        luxury: false,
        review: false,
    };
    const CONSUMABLE: Flags = Flags {
        worn: false,
        consumable: true,
        partner: false,
        undecided: false,
        reweigh: false,
        luxury: false,
        review: false,
    };
    const PARTNER: Flags = Flags {
        worn: false,
        consumable: false,
        partner: true,
        undecided: false,
        reweigh: false,
        luxury: false,
        review: false,
    };

    fn library(weights: &[u32]) -> Library {
        let items = weights
            .iter()
            .zip(1..)
            .map(|(weight, id)| Item {
                id: ItemId(id),
                name: format!("Item {id}"),
                description: String::new(),
                weight: Grams::new(*weight),
                closet_category: ClosetCategoryId(1),
            })
            .collect();
        Library {
            closet_categories: Vec::new(),
            items,
            lists: Vec::new(),
        }
    }

    fn row(item: i64, qty: u32, flags: Flags) -> Row {
        Row {
            id: RowId(item),
            item: ItemId(item),
            position: 0,
            qty,
            flags,
        }
    }

    fn category(rows: Vec<Row>) -> Category {
        Category {
            id: CategoryId(1),
            name: "Gear".to_owned(),
            position: 0,
            rows,
        }
    }

    fn list(categories: Vec<Category>) -> List {
        List {
            id: ListId(1),
            name: "Weekend".to_owned(),
            description: String::new(),
            starred: false,
            kind: ListKind::Gear,
            links: Vec::new(),
            position: 0,
            categories,
        }
    }

    /// Items: 1 tarp 217 g, 2 quilt 754 g, 3 water 1000 g, 4 poles 428 g, 5 tent part 600 g.
    fn gear() -> Library {
        library(&[217, 754, 1000, 428, 600])
    }

    fn of_rows(rows: Vec<Row>) -> Totals {
        Totals::of_category(&category(rows), &gear())
    }

    #[test]
    fn empty_list_has_zero_totals() {
        assert_eq!(
            Totals::of_list(&list(Vec::new()), &gear()),
            Totals::default()
        );
    }

    #[test]
    fn plain_rows_sum_weight_times_quantity() {
        let totals = of_rows(vec![
            row(1, 1, Flags::default()),
            row(2, 2, Flags::default()),
        ]);
        assert_eq!(totals.total, Grams::new(217 + 2 * 754));
        assert_eq!(totals.pack, totals.total);
        assert_eq!(totals.base, totals.total);
        assert_eq!(totals.worn, Grams::new(0));
        assert_eq!(totals.consumable, Grams::new(0));
        assert_eq!((totals.rows, totals.items), (2, 3));
    }

    #[test]
    fn consumable_row_counts_weight_times_quantity() {
        let totals = of_rows(vec![row(1, 1, Flags::default()), row(3, 2, CONSUMABLE)]);
        assert_eq!(totals.total, Grams::new(2217));
        assert_eq!(totals.consumable, Grams::new(2000));
        assert_eq!(totals.base, Grams::new(217));
        assert_eq!(totals.pack, Grams::new(2217));
    }

    #[test]
    fn worn_row_counts_one_unit_only() {
        let totals = of_rows(vec![row(4, 3, WORN)]);
        assert_eq!(totals.total, Grams::new(3 * 428));
        assert_eq!(totals.worn, Grams::new(428));
        assert_eq!(totals.pack, Grams::new(2 * 428));
        assert_eq!(totals.base, Grams::new(2 * 428));
    }

    #[test]
    fn worn_row_with_quantity_one() {
        let totals = of_rows(vec![row(4, 1, WORN)]);
        assert_eq!(totals.worn, Grams::new(428));
        assert_eq!(totals.pack, Grams::new(0));
        assert_eq!(totals.base, Grams::new(0));
    }

    #[test]
    fn partner_row_counts_zero_in_every_sum() {
        let totals = of_rows(vec![row(1, 1, Flags::default()), row(5, 2, PARTNER)]);
        assert_eq!(totals.total, Grams::new(217));
        assert_eq!(totals.items, 1);
        assert_eq!(totals.rows, 2);
        let both = Flags {
            worn: true,
            consumable: true,
            partner: true,
            ..Flags::default()
        };
        let totals = of_rows(vec![row(5, 2, both)]);
        assert_eq!(totals.total, Grams::new(0));
        assert_eq!(totals.worn, Grams::new(0));
        assert_eq!(totals.consumable, Grams::new(0));
    }

    #[test]
    fn zero_quantity_row_counts_zero_in_every_sum() {
        let worn_consumable = Flags {
            worn: true,
            consumable: true,
            ..Flags::default()
        };
        let totals = of_rows(vec![row(4, 0, WORN), row(3, 0, worn_consumable)]);
        assert_eq!(totals.total, Grams::new(0));
        assert_eq!(totals.worn, Grams::new(0));
        assert_eq!(totals.consumable, Grams::new(0));
        assert_eq!((totals.rows, totals.items), (2, 0));
    }

    #[test]
    fn worn_and_consumable_row_counts_in_both_sums() {
        let flags = Flags {
            worn: true,
            consumable: true,
            ..Flags::default()
        };
        let totals = of_rows(vec![row(3, 2, flags)]);
        assert_eq!(totals.total, Grams::new(2000));
        assert_eq!(totals.worn, Grams::new(1000));
        assert_eq!(totals.consumable, Grams::new(2000));
        assert_eq!(totals.pack, Grams::new(1000));
        assert_eq!(totals.base, Grams::new(0));
    }

    #[test]
    fn list_base_can_differ_from_the_sum_of_category_bases() {
        let both = Flags {
            worn: true,
            consumable: true,
            ..Flags::default()
        };
        let water = category(vec![row(3, 1, both)]);
        let tarp = category(vec![row(1, 1, Flags::default())]);
        let library = gear();
        let all = Totals::of_list(&list(vec![water.clone(), tarp.clone()]), &library);
        assert_eq!(all.base, Grams::new(0));
        let sum = Totals::of_category(&water, &library)
            .base
            .saturating_add(Totals::of_category(&tarp, &library).base);
        assert_eq!(sum, Grams::new(217));
    }

    #[test]
    fn base_never_goes_below_zero() {
        let flags = Flags {
            worn: true,
            consumable: true,
            ..Flags::default()
        };
        let totals = of_rows(vec![row(3, 1, flags)]);
        assert_eq!(totals.total, Grams::new(1000));
        assert_eq!(totals.base, Grams::new(0));
    }

    #[test]
    fn missing_item_counts_zero_and_is_not_a_row() {
        let totals = of_rows(vec![
            row(1, 1, Flags::default()),
            row(99, 4, Flags::default()),
        ]);
        assert_eq!(totals.total, Grams::new(217));
        assert_eq!((totals.rows, totals.items), (1, 1));
    }

    #[test]
    fn other_flags_do_not_change_the_sums() {
        let flags = Flags {
            undecided: true,
            reweigh: true,
            luxury: true,
            ..Flags::default()
        };
        let totals = of_rows(vec![row(2, 1, flags)]);
        assert_eq!(totals.total, Grams::new(754));
        assert_eq!(totals.base, Grams::new(754));
    }

    #[test]
    fn review_changes_no_total() {
        let marked = |flags: Flags| Flags {
            review: true,
            ..flags
        };
        for flags in [Flags::default(), WORN, CONSUMABLE, PARTNER] {
            let plain = of_rows(vec![row(1, 2, flags), row(2, 1, Flags::default())]);
            let reviewed = of_rows(vec![
                row(1, 2, marked(flags)),
                row(2, 1, marked(Flags::default())),
            ]);
            assert_eq!(plain, reviewed, "{flags:?}");
        }
    }

    #[test]
    fn sums_saturate_instead_of_wrapping() {
        let library = library(&[u32::MAX, 10]);
        let rows = [row(1, 2, Flags::default()), row(2, 1, Flags::default())];
        let totals = Totals::of_category(&category(rows.to_vec()), &library);
        assert_eq!(totals.total, Grams::new(u32::MAX));
        assert_eq!(totals.pack, Grams::new(u32::MAX));
    }

    #[test]
    fn list_sums_all_categories() {
        let first = category(vec![row(1, 1, Flags::default())]);
        let second = category(vec![row(2, 1, Flags::default()), row(4, 1, WORN)]);
        let library = gear();
        let all = Totals::of_list(&list(vec![first.clone(), second.clone()]), &library);
        let one = Totals::of_category(&first, &library);
        let two = Totals::of_category(&second, &library);
        assert_eq!(all.total, one.total.saturating_add(two.total));
        assert_eq!(all.worn, Grams::new(428));
        assert_eq!((all.rows, all.items), (3, 3));
    }

    #[test]
    fn measure_picks_the_matching_sum() {
        let totals = of_rows(vec![
            row(1, 1, Flags::default()),
            row(3, 2, CONSUMABLE),
            row(4, 1, WORN),
        ]);
        assert_eq!(totals.measure(Measure::Total), totals.total);
        assert_eq!(totals.measure(Measure::Base), totals.base);
        assert_eq!(totals.measure(Measure::Worn), Grams::new(428));
        assert_eq!(totals.measure(Measure::Consumable), Grams::new(2000));
    }

    #[test]
    fn lighterpack_example() {
        // Base 217 + 754 + 4188 = 5159 g, worn 1981 g, consumable 925 + 2 * 1000 = 2925 g.
        let library = library(&[217, 754, 4188, 1981, 925, 1000, 600]);
        let rows = vec![
            row(1, 1, Flags::default()),
            row(2, 1, Flags::default()),
            row(3, 1, Flags::default()),
            row(4, 1, WORN),
            row(5, 1, CONSUMABLE),
            row(6, 2, CONSUMABLE),
            row(7, 3, PARTNER),
        ];
        let totals = Totals::of_list(&list(vec![category(rows)]), &library);
        assert_eq!(totals.total, Grams::new(10065));
        assert_eq!(totals.worn, Grams::new(1981));
        assert_eq!(totals.consumable, Grams::new(2925));
        assert_eq!(totals.base, Grams::new(5159));
        assert_eq!(totals.pack, Grams::new(8084));
    }
}
