//! The left pane: `Closet` and `Lists` on top with a rule under them, then the starred lists
//! with a rule under them, then the other lists. Only the lists under the last rule scroll. A
//! short pane scrolls the whole list.

use ratatui::{Frame, layout::Rect, text::Span};
use tuilibr::cells;

use crate::{
    model::{Grams, List, Totals},
    tui::gear::{
        app::{App, EntryList, FIXED_ENTRIES, Pane, Selection},
        draw::icon::KindIcon,
        format::{self, STAR},
        frame::{self, ENTRY_ROWS, EntryView},
        pictures::PictureCache,
    },
};

/// Draws the entries and stores the rows of each entry for the mouse. Returns the rows of the
/// rules under the pinned groups. A compact list has no rule.
pub(super) fn draw_entries(
    frame: &mut Frame<'_>,
    app: &mut App,
    pictures: &mut PictureCache,
    area: Rect,
) -> Vec<u16> {
    let pinned = pinned_rows(app.starred);
    let list = if area.height < pinned.saturating_add(ENTRY_ROWS) {
        EntryList::Compact
    } else {
        EntryList::Split
    };
    if list != app.entry_list {
        app.entry_list = list;
        app.entry_scroll = 0;
    }
    app.entry_rows = if list == EntryList::Compact {
        usize::from(area.height / ENTRY_ROWS)
    } else {
        usize::from(area.height.saturating_sub(pinned) / ENTRY_ROWS)
    }
    .max(1);
    app.keep_entry_visible();
    app.mouse.layout.entries = draw_slots(frame, app, pictures, area);
    if list == EntryList::Compact || area.is_empty() {
        return Vec::new();
    }
    rule_offsets(app.starred)
        .into_iter()
        .map(|offset| area.y + offset)
        .collect()
}

/// The rows of the fixed entries, the starred lists and the rules under them.
fn pinned_rows(starred: usize) -> u16 {
    rule_offsets(starred).last().map_or(0, |offset| offset + 1)
}

/// The row offsets of the rules: one under the fixed entries, one under the starred lists.
fn rule_offsets(starred: usize) -> Vec<u16> {
    let fixed = cells::to_u16(FIXED_ENTRIES).saturating_mul(ENTRY_ROWS);
    if starred == 0 {
        return vec![fixed];
    }
    let starred = cells::to_u16(starred).saturating_mul(ENTRY_ROWS);
    vec![fixed, fixed.saturating_add(1).saturating_add(starred)]
}

/// The entry index and the row offset of each entry on the screen.
fn slots(app: &App) -> Vec<(usize, u16)> {
    if app.entry_list == EntryList::Compact {
        return (app.entry_scroll..app.entries.len())
            .take(app.entry_rows)
            .enumerate()
            .map(|(slot, index)| (index, cells::to_u16(slot).saturating_mul(ENTRY_ROWS)))
            .collect();
    }
    let rules = rule_offsets(app.starred);
    let fixed = (0..FIXED_ENTRIES).map(|index| (index, cells::to_u16(index) * ENTRY_ROWS));
    let starred = (0..app.starred).map(|slot| {
        let offset = rules[0] + 1 + cells::to_u16(slot).saturating_mul(ENTRY_ROWS);
        (FIXED_ENTRIES + slot, offset)
    });
    let below = pinned_rows(app.starred);
    let others = (FIXED_ENTRIES + app.starred + app.entry_scroll..app.entries.len())
        .take(app.entry_rows)
        .enumerate()
        .map(|(slot, index)| {
            let offset = below.saturating_add(cells::to_u16(slot).saturating_mul(ENTRY_ROWS));
            (index, offset)
        });
    fixed.chain(starred).chain(others).collect()
}

/// Returns the entry index and the rows of each drawn entry, for the mouse.
fn draw_slots(
    frame: &mut Frame<'_>,
    app: &App,
    pictures: &mut PictureCache,
    inner: Rect,
) -> Vec<(usize, Rect)> {
    let mut entries = Vec::new();
    for (index, offset) in slots(app) {
        let rect = Rect {
            y: inner.y.saturating_add(offset),
            height: ENTRY_ROWS,
            ..inner
        }
        .intersection(inner);
        if rect.is_empty() {
            continue;
        }
        draw_entry(frame, app, pictures, index, rect);
        entries.push((index, rect));
    }
    entries
}

/// Two rows beside the icon: the name with the pill, and the weights or the counts below.
fn draw_entry(
    frame: &mut Frame<'_>,
    app: &App,
    pictures: &mut PictureCache,
    index: usize,
    area: Rect,
) {
    let Some(&entry) = app.entries.get(index) else {
        return;
    };
    let selected = index == app.entry_cursor;
    let focused = app.pane == Pane::Lists;
    let (icon, (name, count, second_row)) = match entry {
        Selection::Closet => (KindIcon::closet(), closet_entry(app)),
        Selection::Lists => (KindIcon::lists(), lists_entry(app)),
        Selection::List(_) => {
            let Some(list) = app.list_at(index) else {
                return;
            };
            (KindIcon::of_kind(list.kind), list_entry(app, list))
        }
    };
    let view = EntryView {
        name,
        faint: false,
        count: u32::try_from(count).unwrap_or(u32::MAX),
        second_row: (
            vec![Span::styled(
                second_row,
                frame::secondary(selected, focused),
            )],
            Vec::new(),
        ),
        selected,
        focused,
    };
    let mut icon = icon.picture(pictures);
    frame::draw_entry(frame, &mut icon, view, area);
}

/// `Closet` with the item count, and the categories and the weight of all items below.
fn closet_entry(app: &App) -> (String, usize, String) {
    let library = &app.library;
    let weight: Grams = library.items.iter().map(|item| item.weight).sum();
    let second = format!(
        "{} · {weight}",
        format::count(library.closet_categories.len(), "category", "categories")
    );
    ("Closet".to_owned(), library.items.len(), second)
}

/// `Lists` with the list count, and the starred lists below.
fn lists_entry(app: &App) -> (String, usize, String) {
    let lists = &app.library.lists;
    let starred = lists.iter().filter(|list| list.starred).count();
    (
        "Lists".to_owned(),
        lists.len(),
        format!("{starred} starred"),
    )
}

/// A list with the star, the row count, and the base and the total below.
fn list_entry(app: &App, list: &List) -> (String, usize, String) {
    let totals = Totals::of_list(list, &app.library);
    let name = if list.starred {
        format!("{STAR} {}", list.name)
    } else {
        list.name.clone()
    };
    let second = format!("base {} · total {}", totals.base, totals.total);
    (name, totals.rows, second)
}
