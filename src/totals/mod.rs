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
mod tests;
