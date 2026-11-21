//! The chart of a list: one row per category with the name, the bar and the weight of the
//! measure. Each bar takes the colour of its category. The category of the cursor shows its
//! name in its colour, and its name and its bar in bold.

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
    tui::{
        app::App,
        colors,
        draw::body::{fit, right, widest},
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
        .enumerate()
        .map(|(position, ((category, bar_text), weight_text))| {
            let color = colors::category_color(position);
            let (name_style, bar_style) = if Some(category.id) == selected {
                let bold = Style::new().add_modifier(Modifier::BOLD);
                (bold.fg(color), bold.fg(color))
            } else {
                (Style::new(), Style::new().fg(color))
            };
            Line::from(vec![
                Span::styled(fit(&category.name, name), name_style),
                Span::raw(" "),
                Span::styled(fit(&bar_text, bar), bar_style),
                Span::raw(" "),
                Span::raw(right(&weight_text, weight)),
            ])
        })
        .collect()
}
