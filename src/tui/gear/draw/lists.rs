//! The lists view: one row per list with the star, the name, the rows, the four weights and the
//! description. A row of column titles stays on top. A rule parts the templates from the trip
//! lists.

use ratatui::{
    Frame,
    layout::Rect,
    text::{Line, Span},
    widgets::Paragraph,
};

use crate::{
    model::{List, Totals},
    tui::gear::{
        app::{App, ContentLine},
        colors,
        draw::body::{draw_body, fit, right, widest},
        format::STAR,
        frame,
    },
};

/// The titles of the number columns, in their order.
const TITLES: [&str; 5] = ["rows", "total", "base", "worn", "consumable"];
/// The star slot and its gap.
const STAR_COLUMNS: usize = 2;
/// The name column never gets narrower than this, so the name stays readable.
const NAME_MIN: usize = 8;

/// Draws the column titles and the lists into `area`.
pub(super) fn draw_lists(frame: &mut Frame<'_>, app: &mut App, area: Rect) {
    let lists: Vec<&List> = app
        .content_lines()
        .iter()
        .filter_map(|line| match line {
            ContentLine::List(id) => app.library.list(*id),
            _ => None,
        })
        .collect();
    let rows: Vec<[String; 5]> = lists.iter().map(|list| numbers(app, list)).collect();
    let columns = Columns::new(&lists, &rows, usize::from(area.width));
    let titles = Rect { height: 1, ..area }.intersection(area);
    frame.render_widget(
        Paragraph::new(columns.titles()).style(colors::neutral_heading()),
        titles,
    );
    let mut drawn = lists.iter().zip(&rows);
    let rule = "─".repeat(usize::from(area.width));
    let lines = app
        .content_lines()
        .iter()
        .filter_map(|line| match line {
            ContentLine::List(_) => drawn
                .next()
                .map(|(list, numbers)| columns.list_line(list, numbers)),
            _ => Some(Line::from(Span::styled(rule.clone(), frame::dim()))),
        })
        .collect();
    let body = Rect {
        y: area.y.saturating_add(titles.height),
        height: area.height.saturating_sub(titles.height),
        ..area
    };
    draw_body(frame, app, body, lines);
}

/// The texts of the number columns of `list`.
fn numbers(app: &App, list: &List) -> [String; 5] {
    let totals = Totals::of_list(list, &app.library);
    [
        totals.rows.to_string(),
        totals.total.to_string(),
        totals.base.to_string(),
        totals.worn.to_string(),
        totals.consumable.to_string(),
    ]
}

/// The widths of the columns. A narrow pane shows only the first number columns.
struct Columns {
    name: usize,
    numbers: Vec<usize>,
}

impl Columns {
    /// Each number column takes its widest text or its title. The last number columns go away
    /// when the name has less than `NAME_MIN` cells. The name column takes the rest, up to the
    /// longest name.
    fn new(lists: &[&List], rows: &[[String; 5]], width: usize) -> Self {
        let mut numbers: Vec<usize> = (0..TITLES.len())
            .map(|column| {
                widest(
                    rows.iter().map(|row| row[column].as_str()),
                    TITLES[column].len(),
                )
            })
            .collect();
        let fixed = |numbers: &[usize]| numbers.iter().map(|width| width + 2).sum::<usize>();
        while !numbers.is_empty() && STAR_COLUMNS + NAME_MIN + fixed(&numbers) > width {
            numbers.pop();
        }
        let room = width
            .saturating_sub(STAR_COLUMNS + fixed(&numbers))
            .max(NAME_MIN);
        let name = widest(lists.iter().map(|list| list.name.as_str()), 4).min(room);
        Self { name, numbers }
    }

    /// The row of column titles, as a block in the neutral colour of the headings.
    fn titles(&self) -> Line<'static> {
        let mut text = format!("{}{}", " ".repeat(STAR_COLUMNS), fit("name", self.name));
        for (title, &width) in TITLES.iter().zip(&self.numbers) {
            text.push_str("  ");
            text.push_str(&right(title, width));
        }
        text.push_str("  description");
        Line::from(Span::styled(text, colors::neutral_heading()))
    }

    /// One list: the star, the name, the numbers and the description. The description comes
    /// last, so a narrow pane cuts it first.
    fn list_line(&self, list: &List, numbers: &[String; 5]) -> Line<'static> {
        let star = if list.starred {
            format!("{STAR} ")
        } else {
            " ".repeat(STAR_COLUMNS)
        };
        let mut spans = vec![Span::raw(star), Span::raw(fit(&list.name, self.name))];
        for (number, &width) in numbers.iter().zip(&self.numbers) {
            spans.push(Span::raw("  "));
            spans.push(Span::raw(right(number, width)));
        }
        if !list.description.is_empty() {
            spans.push(Span::raw("  "));
            spans.push(Span::styled(list.description.clone(), frame::note()));
        }
        Line::from(spans)
    }
}
