//! The list of the adventures: two groups with a heading each, `Planned` first, then `Done`
//! under a rule. The planned adventures sort by the start date, the earliest first and the ones
//! without a date last. The done adventures sort by the start date, the latest first.

use std::cmp::Reverse;

use crate::{
    model::{Adventure, Status},
    tui::routes::app::App,
};

/// One line of the list on the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Line {
    /// The heading of a group, with the number of its adventures.
    Heading(Status),
    /// One of the two rows of the entry of `order[index]`.
    Entry { index: usize, row: u16 },
    /// The rule between the two groups.
    Rule,
}

impl App {
    /// Sorts the adventures into the two groups and applies the filter.
    pub(crate) fn refresh_order(&mut self) {
        let filter = self.filter.text().to_lowercase();
        let matches = |adventure: &Adventure| {
            filter.is_empty()
                || adventure.name.to_lowercase().contains(&filter)
                || adventure
                    .region
                    .as_ref()
                    .is_some_and(|region| region.to_lowercase().contains(&filter))
        };
        let (mut planned, mut done): (Vec<usize>, Vec<usize>) = (0..self.adventures.len())
            .filter(|&index| matches(&self.adventures[index]))
            .partition(|&index| self.adventures[index].status == Status::Planned);
        let start = |index: &usize| self.adventures[*index].start_date;
        planned.sort_by_key(|index| (start(index).is_none(), start(index)));
        done.sort_by_key(|index| Reverse(start(index)));
        self.planned = planned.len();
        self.order = planned.into_iter().chain(done).collect();
        self.cursor = self.cursor.min(self.order.len().saturating_sub(1));
    }

    /// The selected adventure. `None` while the filter hides every adventure.
    pub(crate) fn selected(&self) -> Option<&Adventure> {
        self.adventure_at(self.cursor)
    }

    /// The adventure of the entry `index` of `order`.
    pub(crate) fn adventure_at(&self, index: usize) -> Option<&Adventure> {
        self.order
            .get(index)
            .and_then(|&adventure| self.adventures.get(adventure))
    }

    /// The lines of the list: the heading of the planned group, its entries, the rule, the
    /// heading of the done group and its entries.
    pub(crate) fn lines(&self) -> Vec<Line> {
        let entry = |index: usize| [0, 1].map(|row| Line::Entry { index, row });
        let mut lines = vec![Line::Heading(Status::Planned)];
        lines.extend((0..self.planned).flat_map(entry));
        lines.push(Line::Rule);
        lines.push(Line::Heading(Status::Done));
        lines.extend((self.planned..self.order.len()).flat_map(entry));
        lines
    }

    /// The first line of the entry `index`.
    pub(crate) const fn entry_line(&self, index: usize) -> usize {
        if index < self.planned {
            1 + index * 2
        } else {
            3 + index * 2
        }
    }

    /// The number of adventures in the group of `status`.
    pub(crate) const fn group_count(&self, status: Status) -> usize {
        match status {
            Status::Planned => self.planned,
            Status::Done => self.order.len() - self.planned,
        }
    }
}
