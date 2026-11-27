//! One row of a band and its line on the screen: the label in the gutter, the y-axis and the
//! cells. The rules across the band are rows of their own.

use ratatui::{
    style::Style,
    text::{Line, Span},
};

use super::{Band, CROSSING, Cell, GUTTER, HEADING_MIDNIGHT, LABEL_COLUMNS, RULE};
use crate::tui::weather::{
    format,
    frame::{self, display_width, truncate_width},
};

/// Where the rule under the headings meets the y-axis, which starts below it.
const AXIS_START: char = '┬';

/// Where the rule above the hour axis meets the y-axis, which ends above it.
const AXIS_END: char = '┴';

/// What a row is, for the line of the current time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    /// A curve or a bar row, or the rule above the hour axis. The line of the current time
    /// covers it.
    Chart,
    /// The headings and the rule under them, the icons, the wind and the dividers around them.
    /// The line of the current time leaves them free.
    Free,
    /// The hour axis. It shows `NOW` at the current time.
    Axis,
}

/// What the gutter of a row shows at the y-axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Axis {
    /// No y-axis: the headings and the hour axis.
    None,
    /// The y-axis line next to the label: the curve, the icons, the wind and the bars.
    Line,
    /// A rule across the whole gutter that meets the y-axis with this character.
    Rule(char),
}

/// One row of a band: the label in the gutter and the cells right of it.
#[derive(Debug, Clone)]
pub(super) struct Row {
    pub(super) label: String,
    pub(super) label_style: Style,
    /// A glyph in its own style before the label.
    pub(super) mark: Option<Cell>,
    pub(super) axis: Axis,
    pub(super) kind: Kind,
    pub(super) cells: Vec<Cell>,
}

impl Row {
    /// A row without a label in the gutter.
    pub(super) const fn text(kind: Kind, cells: Vec<Cell>) -> Self {
        Self {
            label: String::new(),
            label_style: Style::new(),
            mark: None,
            axis: Axis::None,
            kind,
            cells,
        }
    }
}

impl Band<'_> {
    /// The thin rule under the headings, across the gutter and each day column. It meets the
    /// y-axis with `┬`, where the axis starts, and crosses each midnight line with `┼`.
    pub(super) fn rule_row(&self) -> Row {
        Row {
            kind: Kind::Free,
            ..self.ruled(AXIS_START)
        }
    }

    /// The divider above and under the icons and the wind: the same line as the rule, but it
    /// crosses the y-axis with `┼`. The line of the current time does not cross it.
    pub(super) fn divider_row(&self) -> Row {
        Row {
            kind: Kind::Free,
            ..self.ruled(CROSSING)
        }
    }

    /// The rule under the bars and above the hour axis. It ends the y-axis with `┴`.
    pub(super) fn bottom_row(&self) -> Row {
        self.ruled(AXIS_END)
    }

    /// A rule across the gutter and the chart that meets the y-axis with `axis`.
    fn ruled(&self, axis: char) -> Row {
        Row {
            axis: Axis::Rule(axis),
            ..Row::text(Kind::Chart, self.crossed((RULE, frame::dim()), CROSSING))
        }
    }
}

/// The line of a row: the gutter, then the cells with their styles.
pub(super) fn line(row: Row) -> Line<'static> {
    let mut spans = gutter(&row);
    let mut text = String::new();
    let mut style = None;
    for (character, cell_style) in row.cells {
        if let Some(previous) = style
            && previous != cell_style
        {
            spans.push(Span::styled(std::mem::take(&mut text), previous));
        }
        style = Some(cell_style);
        text.push(character);
    }
    if let Some(style) = style {
        spans.push(Span::styled(text, style));
    }
    Line::from(spans)
}

/// The gutter of a row: the label right-aligned with its glyph slot before it, then the
/// y-axis. A rule row draws its rule across the whole gutter instead.
fn gutter(row: &Row) -> Vec<Span<'static>> {
    let axis = match row.axis {
        Axis::None => ' ',
        Axis::Line => HEADING_MIDNIGHT,
        Axis::Rule(crossing) => {
            let rule = RULE.to_string().repeat(GUTTER - 1);
            return vec![Span::styled(format!("{rule}{crossing}"), frame::dim())];
        }
    };
    let mark = row
        .mark
        .map(|(glyph, style)| Span::styled(format::slot(glyph), style));
    let columns = LABEL_COLUMNS - mark.as_ref().map_or(0, Span::width);
    let label = truncate_width(&row.label, columns);
    let padding = " ".repeat(columns - display_width(&label));
    std::iter::once(Span::raw(padding))
        .chain(mark)
        .chain([
            Span::styled(label, row.label_style),
            Span::styled(axis.to_string(), frame::dim()),
        ])
        .collect()
}
