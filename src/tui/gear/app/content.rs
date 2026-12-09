//! The lines of the right pane that the cursor stands on. Each view of the right pane gives its
//! lines here, so the keys, the draw and the mouse count the same lines.

use std::collections::HashMap;

use crate::{
    model::{
        AdventureId, CategoryId, ClosetCategoryId, Item, ItemId, LinkId, List, ListId, Row, RowId,
    },
    tui::{
        gear::{
            app::{App, ListView, Selection},
            format,
        },
        links::adventures_of,
        picker,
    },
};

/// One line of the right pane. The cursor stands on every line but an empty line and a note line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ContentLine {
    /// The heading of a closet category in the closet view.
    ClosetCategory(ClosetCategoryId),
    /// An item in the closet view.
    Item(ItemId),
    /// A row of the lists table.
    List(ListId),
    /// The heading of a category in a list.
    Category(CategoryId),
    /// A row of a list, with its category, so an edit knows the category of the cursor.
    Row(CategoryId, RowId),
    /// The empty line before each heading but the first. The cursor never stands on it.
    Blank,
    /// The line at this index of the wrapped note of a list, above the links in the details.
    /// The cursor never stands on it, and the note scrolls with the lines below it.
    Note(usize),
    /// The heading of the links in the details of a list. `a` adds a link there.
    Links,
    /// A link in the details of a list. Enter opens its URL.
    Link(LinkId),
    /// The heading of the adventures that use the list, in its details.
    Routes,
    /// An adventure that uses the list. Enter and `gr` open it in the Routes tab.
    Adventure(AdventureId),
}

impl ContentLine {
    /// `true` for a line that the cursor can stand on: every line but an empty line and a note
    /// line.
    pub(crate) const fn takes_cursor(self) -> bool {
        !matches!(self, Self::Blank | Self::Note(_))
    }
}

impl App {
    /// The lines of the view of the selected entry, narrowed by the filter of the right pane.
    pub(crate) fn content_lines(&self) -> Vec<ContentLine> {
        match self.selection() {
            Selection::Closet => self.closet_lines(),
            Selection::Lists => self.list_lines(),
            Selection::List(_) => {
                self.selected_list()
                    .map_or_else(Vec::new, |list| match self.list_view {
                        ListView::Rows => self.row_lines(list),
                        ListView::Details => self.detail_lines(list),
                    })
            }
        }
    }

    /// The line under the cursor of the right pane.
    pub(crate) fn content_line(&self) -> Option<ContentLine> {
        self.content_lines().get(self.content_cursor).copied()
    }

    /// The category of the cursor in a list, for the edits of its rows.
    pub(crate) fn selected_category(&self) -> Option<CategoryId> {
        match self.content_line()? {
            ContentLine::Category(category) | ContentLine::Row(category, _) => Some(category),
            ContentLine::ClosetCategory(_)
            | ContentLine::Item(_)
            | ContentLine::List(_)
            | ContentLine::Blank
            | ContentLine::Note(_)
            | ContentLine::Links
            | ContentLine::Link(_)
            | ContentLine::Routes
            | ContentLine::Adventure(_) => None,
        }
    }

    /// The number of lists that use each item, for the closet view.
    pub(crate) fn item_uses(&self) -> HashMap<ItemId, usize> {
        let mut uses = HashMap::new();
        for list in &self.library.lists {
            let mut items: Vec<ItemId> = list
                .categories
                .iter()
                .flat_map(|category| category.rows.iter().map(|row| row.item))
                .collect();
            items.sort_unstable_by_key(|item| item.0);
            items.dedup();
            for item in items {
                *uses.entry(item).or_insert(0) += 1;
            }
        }
        uses
    }

    /// `true` when the filter of the right pane matches the name or the description of `list`.
    pub(crate) fn list_matches(&self, list: &List) -> bool {
        picker::matches_any(
            &self.content_filter_text(),
            [list.name.as_str(), list.description.as_str()],
        )
    }

    /// The filter of the right pane in lower case, for the match without case.
    fn content_filter_text(&self) -> String {
        picker::needle(&self.content_filter)
    }

    /// The closet categories with their items. A heading without a match of the filter goes
    /// away, but an empty category stays while the filter is empty.
    fn closet_lines(&self) -> Vec<ContentLine> {
        let filtering = !self.content_filter.is_empty();
        let filter = self.content_filter_text();
        // One pass over the items, so a closet of many items and categories stays linear.
        let mut by_category: HashMap<ClosetCategoryId, Vec<ContentLine>> = HashMap::new();
        for item in self
            .library
            .items
            .iter()
            .filter(|item| item_matches(&filter, item))
        {
            by_category
                .entry(item.closet_category)
                .or_default()
                .push(ContentLine::Item(item.id));
        }
        let mut lines = Vec::new();
        for category in &self.library.closet_categories {
            let items = by_category.remove(&category.id).unwrap_or_default();
            if filtering && items.is_empty() {
                continue;
            }
            push_heading(&mut lines, ContentLine::ClosetCategory(category.id));
            lines.extend(items);
        }
        lines
    }

    /// One line per list: the templates, a rule, then the trip lists, each group in the order
    /// of the store.
    fn list_lines(&self) -> Vec<ContentLine> {
        let (templates, trips): (Vec<&List>, Vec<&List>) = self
            .library
            .lists
            .iter()
            .filter(|list| self.list_matches(list))
            .partition(|list| list.template);
        let rule = (!templates.is_empty() && !trips.is_empty()).then_some(ContentLine::Blank);
        let line = |list: &List| ContentLine::List(list.id);
        templates
            .into_iter()
            .map(line)
            .chain(rule)
            .chain(trips.into_iter().map(line))
            .collect()
    }

    /// The categories of `list` with their rows in the order of `zo`. A row matches through its
    /// item. The details show the note.
    fn row_lines(&self, list: &List) -> Vec<ContentLine> {
        let filtering = !self.content_filter.is_empty();
        let filter = self.content_filter_text();
        let items = self.library.item_index();
        let mut lines = Vec::new();
        for category in &list.categories {
            let mut rows: Vec<&Row> = category
                .rows
                .iter()
                .filter(|row| {
                    items
                        .get(&row.item)
                        .is_some_and(|item| item_matches(&filter, item))
                })
                .collect();
            if filtering && rows.is_empty() {
                continue;
            }
            self.order.sort(&mut rows, &items);
            push_heading(&mut lines, ContentLine::Category(category.id));
            lines.extend(rows.iter().map(|row| ContentLine::Row(category.id, row.id)));
        }
        lines
    }
}

impl App {
    /// The full note of `list`, then the heading of the links and one line per link, then the
    /// heading of the adventures and one line per adventure. The details have no filter.
    fn detail_lines(&self, list: &List) -> Vec<ContentLine> {
        let note = format::wrap(&list.description, self.content_width);
        let mut lines: Vec<ContentLine> = (0..note.len()).map(ContentLine::Note).collect();
        push_heading(&mut lines, ContentLine::Links);
        lines.extend(list.links.iter().map(|link| ContentLine::Link(link.id)));
        push_heading(&mut lines, ContentLine::Routes);
        lines.extend(
            adventures_of(&self.adventures, list.id)
                .into_iter()
                .map(|adventure| ContentLine::Adventure(adventure.id)),
        );
        lines
    }
}

/// Adds `heading` to `lines`, after an empty line when a heading comes before it.
fn push_heading(lines: &mut Vec<ContentLine>, heading: ContentLine) {
    if !lines.is_empty() {
        lines.push(ContentLine::Blank);
    }
    lines.push(heading);
}

/// `true` when `filter` (`picker::needle`) is empty or is part of the name or the description
/// of `item`.
fn item_matches(filter: &str, item: &Item) -> bool {
    picker::matches_any(filter, [item.name.as_str(), item.description.as_str()])
}
