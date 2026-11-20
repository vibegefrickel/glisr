//! The chart of a list: one row per category with the name, the bar and the weight of the
//! measure. The bar of the category of the cursor takes the accent, the others are dim.

use ratatui::{
    Frame,
    layout::Rect,
    style::Style,
    text::{Line, Span},
    widgets::Paragraph,
};
use tuilibr::cells;

use crate::{
    chart,
    model::{Category, Totals},
    tui::{
        app::App,
        draw::body::{fit, right, widest},
        frame,
    },
};

/// The most rows of the chart. A list with more categories shows the first ones.
pub(super) const MAX_ROWS: usize = 12;

/// Draws one bar per category into `area`, at most one per row.
pub(super) fn draw_chart(frame: &mut Frame<'_>, app: &App, categories: &[Category], area: Rect) {
    let shown = &categories[..categories.len().min(usize::from(area.height))];
    let lines = chart_lines(app, shown, usize::from(area.width));
    for (slot, line) in lines.into_iter().enumerate() {
        let row = Rect {
            y: area.y.saturating_add(cells::to_u16(slot)),
            height: 1,
            ..area
        };
        frame.render_widget(Paragraph::new(line), row);
    }
}

/// The rows of the chart for `width` cells. The name column takes at most a third of the
/// width, the weight column its widest text, and the bars the rest.
fn chart_lines(app: &App, categories: &[Category], width: usize) -> Vec<Line<'static>> {
    let values: Vec<u32> = categories
        .iter()
        .map(|category| {
            Totals::of_category(category, &app.library)
                .measure(app.measure)
                .value()
        })
        .collect();
    let weights: Vec<String> = values.iter().map(|value| format!("{value} g")).collect();
    let weight = widest(weights.iter().map(String::as_str), 0);
    let name = widest(categories.iter().map(|category| category.name.as_str()), 0).min(width / 3);
    let bar = width.saturating_sub(name + 1 + 1 + weight);
    let bars = chart::bars(&values, bar);
    let selected = app.selected_category();
    categories
        .iter()
        .zip(bars)
        .zip(weights)
        .map(|((category, bar_text), weight_text)| {
            let style = bar_style(Some(category.id) == selected);
            Line::from(vec![
                Span::raw(fit(&category.name, name)),
                Span::raw(" "),
                Span::styled(fit(&bar_text, bar), style),
                Span::raw(" "),
                Span::raw(right(&weight_text, weight)),
            ])
        })
        .collect()
}

/// The accent for the bar of the category of the cursor, dim for the others.
const fn bar_style(selected: bool) -> Style {
    if selected {
        Style::new().fg(frame::accent())
    } else {
        frame::dim()
    }
}
