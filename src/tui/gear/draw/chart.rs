//! The chart of a list: one row per category with the name, the bar and the weight of the
//! measure. The last row shows the total of the measure in bold, with the name of the measure in
//! capitals directly left of it. Each bar takes the colour of its category.

use ratatui::{
    Frame,
    layout::Rect,
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
};
use tuilibr::cells;

use crate::{
    chart,
    model::{Category, Totals},
    tui::gear::{
        app::App,
        colors,
        draw::body::{fit, right, widest},
        format,
    },
};

/// The most bars of the chart. A list with more categories shows the first ones.
const MAX_BARS: usize = 12;
/// The lines keep this many rows below the chart, so a short pane drops the chart first.
const BODY_MIN_ROWS: u16 = 3;

/// The rows of the chart in `room` rows below the header rule: one per category up to
/// `MAX_BARS`, and the total. The lines below keep at least `BODY_MIN_ROWS` rows. A list without
/// categories or a pane without room for one bar and the total has no chart.
pub(super) fn chart_rows(categories: usize, room: u16) -> u16 {
    let free = room.saturating_sub(1 + BODY_MIN_ROWS);
    let rows = cells::to_u16(categories.min(MAX_BARS) + 1).min(free);
    if categories == 0 || rows < 2 { 0 } else { rows }
}

/// Draws one bar per category into `area`, one per row, and the total in the last row. The total
/// counts every category, also the ones without room for a bar.
pub(super) fn draw_chart(frame: &mut Frame<'_>, app: &App, categories: &[Category], area: Rect) {
    let bars = usize::from(area.height.saturating_sub(1));
    let lines = chart_lines(app, categories, bars, usize::from(area.width));
    for (slot, line) in lines.into_iter().enumerate() {
        let row = Rect {
            y: area.y.saturating_add(cells::to_u16(slot)),
            height: 1,
            ..area
        };
        frame.render_widget(Paragraph::new(line), row);
    }
}

/// The rows of the first `bars` categories and the total for `width` cells. The name column
/// takes at most a third of the width, the weight column its widest text, and the bars the rest.
fn chart_lines(
    app: &App,
    categories: &[Category],
    bars: usize,
    width: usize,
) -> Vec<Line<'static>> {
    let values: Vec<u32> = categories
        .iter()
        .map(|category| {
            Totals::of_category(category, &app.library)
                .measure(app.measure)
                .value()
        })
        .collect();
    let total: u32 = values.iter().sum();
    let total_text = format!("{total} g");
    let measure = format::measure_name(app.measure).to_uppercase();
    let shown = &categories[..categories.len().min(bars)];
    let values = &values[..shown.len()];
    let weights: Vec<String> = values.iter().map(|value| format!("{value} g")).collect();
    let weight = widest(
        weights
            .iter()
            .map(String::as_str)
            .chain([total_text.as_str()]),
        0,
    );
    let names = shown.iter().map(|category| category.name.as_str());
    let name = widest(names, 0).min(width / 3);
    let bar = width.saturating_sub(name + 1 + 1 + weight);
    let mut lines: Vec<Line<'static>> = shown
        .iter()
        .zip(chart::bars(values, bar))
        .zip(weights)
        .enumerate()
        .map(|(position, ((category, bar_text), weight_text))| {
            Line::from(vec![
                Span::raw(fit(&category.name, name)),
                Span::raw(" "),
                Span::styled(
                    fit(&bar_text, bar),
                    Style::new().fg(colors::category_color(position)),
                ),
                Span::raw(" "),
                Span::raw(right(&weight_text, weight)),
            ])
        })
        .collect();
    let bold = Style::new().add_modifier(Modifier::BOLD);
    let label = format!("{measure} ");
    lines.push(Line::from(vec![
        Span::styled(right(&label, width.saturating_sub(weight)), bold),
        Span::styled(right(&total_text, weight), bold),
    ]));
    lines
}
