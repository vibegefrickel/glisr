//! The header of the right pane and the rule under it, as in wettr. With room, the header has 4
//! rows beside the picture box with the icon: the title, then up to 3 rows of facts. A small pane
//! gets a short header of one row.

use ratatui::{
    Frame,
    layout::Rect,
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
};

use crate::{
    model::{Flags, Grams, Library, List, Totals},
    tui::{
        draw::icon::KindIcon,
        format::{self, CONSUMABLE, LUXURY, PARTNER, REVIEW, REWEIGH, STAR, UNDECIDED, WORN},
        frame::{self, HEADER_ROWS, display_width, lines::rule, spread},
        pictures::PictureCache,
    },
};

/// The rows that the content keeps below the header of 4 rows. A lower pane gets the short
/// header.
const BELOW_MIN_ROWS: u16 = 3;
/// The lowest pane with the header of 4 rows: the header, its rule and the rows below.
const FULL_MIN_HEIGHT: u16 = HEADER_ROWS + 1 + BELOW_MIN_ROWS;
/// The narrowest pane with the header of 4 rows. `frame::draw_header` needs 12 columns for the
/// picture, 2 columns around it and 10 columns for the text.
const FULL_MIN_WIDTH: u16 = 24;
/// Separates the parts of a header row.
const SEPARATOR: &str = " · ";

/// The parts of one row of text: spans without the separators.
type Parts = Vec<Vec<Span<'static>>>;

/// What a header shows. The full header has the title row and the rows of `rows`. The short
/// header has the title and the parts of `short` in one row.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Header {
    icon: KindIcon,
    /// The bold text at the start of the first row.
    title: String,
    /// The dim text at the right edge of the first row.
    right: String,
    /// The rows under the title. Each row has its forms, from the longest to the shortest.
    rows: Vec<Vec<Parts>>,
    /// The parts after the title in the short header.
    short: Parts,
}

impl Header {
    /// The header of a list: the name and the kind, the totals, the counts and the flags.
    pub(super) fn list(library: &Library, list: &List) -> Self {
        let totals = Totals::of_list(list, library);
        let title = if list.starred {
            format!("{} {STAR}", list.name)
        } else {
            list.name.clone()
        };
        let mut rows = vec![totals_forms(&totals), shorter(&count_parts(list))];
        let flags = flag_parts(list);
        if !flags.is_empty() {
            rows.push(shorter(&flags));
        }
        Self {
            icon: KindIcon::of_kind(list.kind),
            title,
            right: list.kind.name().to_owned(),
            rows,
            short: vec![vec![bold(format!("total {}", totals.total))]],
        }
    }

    /// The header of the closet: the item count, the closet category count and the weight.
    pub(super) fn closet(library: &Library) -> Self {
        let weight: Grams = library.items.iter().map(|item| item.weight).sum();
        let parts = plain_parts([
            format::count(library.items.len(), "item", "items"),
            format::count(library.closet_categories.len(), "category", "categories"),
            weight.to_string(),
        ]);
        Self {
            icon: KindIcon::closet(),
            title: "Closet".to_owned(),
            right: String::new(),
            rows: vec![shorter(&parts)],
            short: parts,
        }
    }

    /// The header of the lists table: the list count.
    pub(super) fn lists(library: &Library) -> Self {
        let parts = plain_parts([format::count(library.lists.len(), "list", "lists")]);
        Self {
            icon: KindIcon::lists(),
            title: "Lists".to_owned(),
            right: String::new(),
            rows: vec![shorter(&parts)],
            short: parts,
        }
    }

    /// The rows of the full header in `width` cells.
    fn full_lines(&self, width: usize) -> Vec<Line<'static>> {
        let title = self.title_line(self.left(&[]), width);
        let rows = self.rows.iter().map(|forms| fitted(forms, width));
        std::iter::once(title)
            .chain(rows)
            .take(usize::from(HEADER_ROWS))
            .collect()
    }

    /// The row of the short header in `width` cells. It drops the parts from the end until the
    /// row fits.
    fn short_line(&self, width: usize) -> Line<'static> {
        let count = (0..=self.short.len())
            .rev()
            .find(|&count| spans_width(&self.left(&self.short[..count])) <= width)
            .unwrap_or(0);
        self.title_line(self.left(&self.short[..count]), width)
    }

    /// The bold title with `parts` after it.
    fn left(&self, parts: &[Vec<Span<'static>>]) -> Vec<Span<'static>> {
        let mut left = vec![bold(self.title.clone())];
        for part in parts {
            left.push(Span::raw(SEPARATOR));
            left.extend(part.iter().cloned());
        }
        left
    }

    /// `left` with the dim right text at the right edge when both fit. A narrow row drops the
    /// right text first, then cuts `left` with `…`.
    fn title_line(&self, left: Vec<Span<'static>>, width: usize) -> Line<'static> {
        let right_width = display_width(&self.right);
        if right_width == 0 || spans_width(&left) + 1 + right_width > width {
            return spread(left, Vec::new(), width);
        }
        spread(
            left,
            vec![Span::styled(self.right.clone(), frame::dim())],
            width,
        )
    }
}

/// Draws the header and its rule into `area`. Returns the area below the rule, or `None` when
/// the pane has no room for the rule.
pub(super) fn draw_header(
    frame: &mut Frame<'_>,
    header: &Header,
    pictures: &mut PictureCache,
    area: Rect,
    focused: bool,
) -> Option<Rect> {
    if has_full_room(area) {
        let mut icon = header.icon.picture(pictures);
        let areas = if focused {
            frame::draw_header(frame, Some(&mut icon), area, FULL_MIN_HEIGHT)
        } else {
            frame::draw_dimmed_header(frame, Some(&mut icon), area, FULL_MIN_HEIGHT)
        };
        if let Some(areas) = areas
            && !areas.single_row
        {
            let lines = header.full_lines(usize::from(areas.text.width));
            frame.render_widget(Paragraph::new(lines), areas.text);
            return Some(areas.below);
        }
    }
    draw_short_header(frame, header, area)
}

/// The header of 4 rows needs the rows below it and room for the text beside the picture box.
const fn has_full_room(area: Rect) -> bool {
    area.width >= FULL_MIN_WIDTH && area.height >= FULL_MIN_HEIGHT
}

/// The header of one row and its rule. Returns the area below the rule, or `None` when the pane
/// has no room for the rule.
fn draw_short_header(frame: &mut Frame<'_>, header: &Header, area: Rect) -> Option<Rect> {
    if area.is_empty() {
        return None;
    }
    let row = Rect { height: 1, ..area };
    frame.render_widget(
        Paragraph::new(header.short_line(usize::from(area.width))),
        row,
    );
    if area.height < 2 {
        return None;
    }
    rule(
        frame.buffer_mut(),
        Rect {
            y: row.y + 1,
            ..row
        },
    );
    Some(Rect {
        y: area.y + 2,
        height: area.height - 2,
        ..area
    })
}

/// The first form of `forms` that fits `width`, else the last form cut with `…`.
fn fitted(forms: &[Parts], width: usize) -> Line<'static> {
    let joined: Vec<Vec<Span<'static>>> = forms.iter().map(|parts| joined(parts)).collect();
    let chosen = joined
        .iter()
        .find(|spans| spans_width(spans) <= width)
        .or_else(|| joined.last())
        .cloned()
        .unwrap_or_default();
    spread(chosen, Vec::new(), width)
}

/// The parts with the separator between them.
fn joined(parts: &Parts) -> Vec<Span<'static>> {
    let mut spans = Vec::new();
    for (index, part) in parts.iter().enumerate() {
        if index > 0 {
            spans.push(Span::raw(SEPARATOR));
        }
        spans.extend(part.iter().cloned());
    }
    spans
}

/// The cells of `spans`.
fn spans_width(spans: &[Span<'_>]) -> usize {
    spans.iter().map(Span::width).sum()
}

/// The forms of a row of `parts`: all parts, then one part less each time, down to the first.
fn shorter(parts: &Parts) -> Vec<Parts> {
    (1..=parts.len())
        .rev()
        .map(|count| parts[..count].to_vec())
        .collect()
}

/// Each text as one plain part.
fn plain_parts<const N: usize>(texts: [String; N]) -> Parts {
    texts
        .into_iter()
        .map(|text| vec![Span::raw(text)])
        .collect()
}

/// A span in bold.
fn bold(text: String) -> Span<'static> {
    Span::styled(text, Style::new().add_modifier(Modifier::BOLD))
}

/// The forms of the totals row: pack, base, worn, consumable and the total in bold. A narrow
/// row drops the unit `g` first, so the five numbers fit more often. A narrower row keeps the
/// base and the total, then the total only.
fn totals_forms(totals: &Totals) -> Vec<Parts> {
    let total = |text: String| vec![bold(format!("total {text}"))];
    let numbers = |text: &dyn Fn(Grams) -> String| -> Parts {
        let mut parts = plain_parts([
            format!("pack {}", text(totals.pack)),
            format!("base {}", text(totals.base)),
            format!("worn {}", text(totals.worn)),
            format!("consumable {}", text(totals.consumable)),
        ]);
        parts.push(total(text(totals.total)));
        parts
    };
    vec![
        numbers(&|grams| grams.to_string()),
        numbers(&|grams| grams.value().to_string()),
        vec![
            vec![Span::raw(format!("base {}", totals.base))],
            total(totals.total.to_string()),
        ],
        vec![total(totals.total.to_string())],
    ]
}

/// The counts row: the categories, the rows and the items, which are the sum of the
/// quantities.
fn count_parts(list: &List) -> Parts {
    let rows = list.categories.iter().flat_map(|category| &category.rows);
    let row_count = rows.clone().count();
    let items: u64 = rows.map(|row| u64::from(row.qty)).sum();
    plain_parts([
        format::count(list.categories.len(), "category", "categories"),
        format::count(row_count, "row", "rows"),
        format!("{items} {}", if items == 1 { "item" } else { "items" }),
    ])
}

/// The flags row: the count of the rows with each flag, with the glyph of the flag in its slot
/// of 2 cells. A flag on no row has no part, so a list without flags has no flags row.
fn flag_parts(list: &List) -> Parts {
    let flags: Vec<Flags> = list
        .categories
        .iter()
        .flat_map(|category| &category.rows)
        .map(|row| row.flags)
        .collect();
    let count = |set: fn(&Flags) -> bool| flags.iter().filter(|flags| set(flags)).count();
    [
        (WORN, "worn", count(|flags| flags.worn)),
        (CONSUMABLE, "consumable", count(|flags| flags.consumable)),
        (PARTNER, "partner", count(|flags| flags.partner)),
        (UNDECIDED, "undecided", count(|flags| flags.undecided)),
        (REWEIGH, "reweigh", count(|flags| flags.reweigh)),
        (LUXURY, "luxury", count(|flags| flags.luxury)),
        (REVIEW, "review", count(|flags| flags.review)),
    ]
    .into_iter()
    .filter(|&(_, _, number)| number > 0)
    .map(|(glyph, name, number)| vec![Span::raw(format!("{glyph} {number} {name}"))])
    .collect()
}
